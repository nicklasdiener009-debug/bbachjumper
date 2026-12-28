#!/usr/bin/env python3
"""The fast checks. The same command for people, threads and GitHub.

    python3 tools/ci/check.py            run everything
    python3 tools/ci/check.py rust deps  run only these
    python3 tools/ci/check.py --machine rust   run what GitHub runs on that machine
    python3 tools/ci/check.py --since origin/main   run only what the committed changes since then can affect
    python3 tools/ci/check.py --setup    install what the content check needs, in .venv

Exit code 0 when all are green. Prints the time of each step.
"""
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
import venv
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import old_worlds

ROOT = Path(__file__).resolve().parents[2]
LIMIT_BYTES = 1_000_000
LIMIT_SECONDS = 600
# The factory of the speed step: 10,000 machines, 20 players, half of them on bad lines.
SERVED = "--serve 10 --players 20 --modules 100 --bad-lines"
# Everything that must give the same result on every computer.
SIMULATION = ("base", "content", "api", "factory", "building", "players", "combat", "raids",
              "expeditions", "animals", "terrain", "progress", "trips", "world", "weather", "economy")
FORBIDDEN = {
    r"\bf(32|64)\b": "floating point",
    r"(?<![\w.])\d[\d_]*\.\d": "a number with a decimal point",
    r"\bHash(Map|Set)\b": "a hash map (its order differs from run to run); use BTreeMap",
    r"\b(SystemTime|Instant)\b": "the clock",
    r"\brand::|\bthread_rng\b": "random numbers from outside; use ff-base",
    r"\bthread::current\b": "the current thread",
}


def python():
    inside = ROOT / ".venv" / ("Scripts" if os.name == "nt" else "bin") / "python"
    return str(inside if inside.exists() else sys.executable)


def run(*command, folder=ROOT):
    result = subprocess.run(command, cwd=folder, text=True, capture_output=True)
    # Which test failed is on stdout; a long log on stderr must not push it out.
    return [] if result.returncode == 0 else [f"$ {' '.join(map(str, command))}\n{result.stderr[-3000:]}{result.stdout[-5000:]}"]


def without_comments_and_text(code):
    code = re.sub(r'r#*".*?"#*|"(?:\\.|[^"\\])*"', lambda m: '""' + "\n" * m[0].count("\n"), code, flags=re.S)
    code = re.sub(r"/\*.*?\*/", lambda m: "\n" * m[0].count("\n"), code, flags=re.S)
    return re.sub(r"//[^\n]*", "", code)


def check_lint(root=ROOT):
    return (run("cargo", "fmt", "--all", "--check", folder=root)
            or run("cargo", "clippy", "--workspace", "--all-targets", "--quiet", "--", "-D", "warnings", folder=root))


# The crates of the game client. Their tests build the drawing libraries, so GitHub gives them a machine of their own.
CLIENT_CRATES = ("ff-client-core", "ff-client-lib", "ff-drawing", "ff-menus", "ff-screens", "ff-sound")


def check_rust(root=ROOT):
    """The tests of all crates but the world's, the client's and the server, whose tests are the steps around this one."""
    excluded = [word for name in ("ff-world", "ff-server", *CLIENT_CRATES) for word in ("--exclude", name)]
    return run("cargo", "test", "--workspace", *excluded, "--quiet", folder=root)


def world_tests(root, half):
    """Every other test file of the world, but the long random games; together they pass the time limit on one machine."""
    names = sorted(p.stem for p in (Path(root) / "crates/world/tests").glob("*.rs") if p.stem != "random")
    return [word for name in names[half::2] for word in ("--test", name)]


def check_rust_2(root=ROOT):
    """The world's own tests and half of its test files."""
    return run("cargo", "test", "-p", "ff-world", "--quiet", "--lib", "--bins", *world_tests(root, 0), folder=root)


def check_rust_3(root=ROOT):
    """The world's long random games."""
    return run("cargo", "test", "-p", "ff-world", "--quiet", "--test", "random", folder=root)


def check_rust_4(root=ROOT):
    """The other half of the world's test files, and the examples in its texts."""
    tests = run("cargo", "test", "-p", "ff-world", "--quiet", *world_tests(root, 1), folder=root)
    texts = run("cargo", "test", "-p", "ff-world", "--quiet", "--doc", folder=root)
    return tests + texts


def check_rust_client(root=ROOT):
    """The library the game loads, whose tests play whole games; with the other client crates it passes the time limit."""
    return run("cargo", "test", "-p", "ff-client-lib", "--quiet", folder=root)


def check_rust_client_2(root=ROOT):
    named = [word for name in CLIENT_CRATES if name != "ff-client-lib" for word in ("-p", name)]
    return run("cargo", "test", *named, "--quiet", folder=root)


def server_programs(root=ROOT):
    """What to ask cargo for, one for each test program of the server: with the examples in its documentation everything `cargo test` runs."""
    said = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=root, check=True, text=True, capture_output=True)
    targets = next(p["targets"] for p in json.loads(said.stdout)["packages"] if p["name"] == "ff-server")
    return [["--lib"], ["--bins"], *(["--test", t["name"]] for t in targets if t["kind"] == ["test"])]


# The server's tests take longest and mostly wait for a clock, so GitHub divides them over four machines. These
# are the long ones of the second, third and fourth; the first runs every program that is not named here, a new one too.
SERVER_PARTS = (("old_saves", "raid_hour", "yards", "cheats"),
                ("killed", "farms", "power_grid", "late_machines"),
                ("other_worlds", "expedition", "grass_fire", "flocks"))


def in_part(program, part):
    name = program[-1]
    if part:
        return name in SERVER_PARTS[part - 1]
    return not any(name in names for names in SERVER_PARTS)


def check_server(root=ROOT, part=0):
    """Real servers and players. They mostly wait for a clock, so `waits` runs beside the others."""
    # The examples in the documentation are compiled when they run, and that would disturb those who keep time.
    problems = (run("cargo", "test", "-p", "ff-server", "--no-run", "--quiet", folder=root)
                or (run("cargo", "test", "-p", "ff-server", "--doc", "--quiet", folder=root) if part == 0 else []))
    if problems:
        return problems
    def one_by_one(programs, *how):
        return sum((run("cargo", "test", "-p", "ff-server", "--quiet", *which, "--", *how, folder=root) for which in programs), [])
    programs = [p for p in server_programs(root) if in_part(p, part)]
    # More of the tests of `waits` run at once than there are cores, because they mostly wait. No more than two
    # programs side by side: they measure time, and a busy machine disturbs them.
    with ThreadPoolExecutor() as pool:
        waits = pool.submit(one_by_one, [p for p in programs if p[-1] == "waits"], "--test-threads=8")
        return one_by_one([p for p in programs if p[-1] != "waits"]) + waits.result()


def check_server_2(root=ROOT):
    return check_server(root, 1)


def check_server_3(root=ROOT):
    return check_server(root, 2)


def check_server_4(root=ROOT):
    return check_server(root, 3)


def check_client_rust(root=ROOT):
    """The client's own Rust workspaces, which build against the engine and are not part of the one above."""
    for file in sorted((root / "client").rglob("Cargo.toml")):
        if "[workspace]" in file.read_text("utf-8").splitlines():
            problems = (run("cargo", "fmt", "--all", "--check", folder=file.parent)
                        or run("cargo", "clippy", "--workspace", "--all-targets", "--locked", "--quiet", "--", "-D", "warnings", folder=file.parent)
                        or run("cargo", "test", "--workspace", "--locked", "--quiet", folder=file.parent))
            if problems:
                return [f"{file.parent.relative_to(root)}: {problem}" for problem in problems]
    return []


def check_simulation(root=ROOT):
    """No source of different results in the simulation."""
    problems = []
    for crate in SIMULATION:
        for file in sorted((root / "crates" / crate / "src").rglob("*.rs")):
            for number, line in enumerate(without_comments_and_text(file.read_text("utf-8")).splitlines(), 1):
                for pattern, what in FORBIDDEN.items():
                    if re.search(pattern, line):
                        problems.append(f"{file.relative_to(root)}:{number}: {what}")
    return problems


def check_deps(root=ROOT):
    """Crates use only what tools/ci/dependencies.toml allows."""
    rules = tomllib.loads((root / "tools/ci/dependencies.toml").read_text("utf-8"))
    problems = []
    folders = {f.parent.name for f in root.glob("crates/*/Cargo.toml")}
    for name in sorted(folders ^ set(rules["internal"])):
        problems.append(f"{name}: is in crates/ or in dependencies.toml, but not in both")
    for name in sorted(folders & set(rules["internal"])):
        file = tomllib.loads((root / "crates" / name / "Cargo.toml").read_text("utf-8"))
        tables = [file, *file.get("target", {}).values()]
        for table in tables:
            for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
                for used, spec in table.get(kind, {}).items():
                    real = spec.get("package", used) if isinstance(spec, dict) else used
                    inner = real.removeprefix("ff-")
                    if real.startswith("ff-"):
                        if inner not in rules["internal"][name]:
                            problems.append(f"{name}: may not use {inner}")
                    elif name not in rules["outside"].get(real, []):
                        problems.append(f"{name}: outside library {real} is not allowed for it")
    return problems


def check_files(root=ROOT):
    """No large files, no secrets by name, no broken links, nothing left over from a merge."""
    listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "-z"], cwd=root,
                            capture_output=True, text=True)
    if listed.returncode:
        return ["git ls-files failed: " + listed.stderr.strip()]
    problems = []
    for name in filter(None, listed.stdout.split("\0")):
        file = root / name
        if not file.is_file():
            continue
        if file.stat().st_size > LIMIT_BYTES:
            problems.append(f"{name}: {file.stat().st_size:,} bytes; large files go into a release pack")
        if file.name == ".env" or file.suffix in (".pem", ".key", ".p12"):
            problems.append(f"{name}: looks like a secret")
        with file.open("rb") as content:
            for number, line in enumerate(content, 1):
                if re.match(rb"(<{7}|>{7}|\|{7})( |\r?$)", line):
                    problems.append(f"{name}:{number}: a marker left over from a merge")
        if file.suffix == ".md":
            for link in re.findall(r"\]\(([^)\s]+)\)", file.read_text("utf-8")):
                target = link.split("#")[0]
                if target and "://" not in target and not (file.parent / target).exists():
                    problems.append(f"{name}: link to {target}, which does not exist")
    return problems


# The repository is public. These are never right in it, not even for a moment.
SECRETS = {
    r"-----BEGIN [A-Z ]*PRIVATE KEY": "a private key",
    r"\b(gh[pousr]_[A-Za-z0-9]{30,}|github_pat_\w{30,})": "a GitHub token",
    r"\bsk-[A-Za-z0-9_-]{20,}": "an API key",
    r"\b(AKIA|ASIA)[A-Z0-9]{16}\b": "an Amazon key",
    r"\bAIza[A-Za-z0-9_-]{35}": "a Google key",
    r"\bxox[abprs]-[A-Za-z0-9-]{10,}": "a Slack token",
    r"(?i)\b(password|passwd|secret|api_?key|access_?token)\b[\"']?\s*[:=]\s*[\"'][^\"'\s]{8,}[\"']": "a password or key",
    r"://[^/\s:@\"'`]+:[^/\s@\"'`]+@": "a password in an address",
    r"\b[\w.+-]+@(gmail|icloud|me|outlook|hotmail|live|yahoo|proton|protonmail)\.\w+": "a personal mail address",
    r"\bSecurityToken\s*=": "a token that Unreal wrote into its settings",
    r"(?<![\w.])/(home|Users)/[A-Za-z0-9_.-]+/|(?<![\w.])/mnt/project[-]files|\b[A-Z]:\\Users\\": "a folder of someone's own machine",
}


def check_secrets(root=ROOT):
    """Nothing private in a public repository. Never prints what it found."""
    listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "-z"], cwd=root,
                            capture_output=True, text=True)
    if listed.returncode:
        return ["git ls-files failed: " + listed.stderr.strip()]
    problems = []
    for name in filter(None, listed.stdout.split("\0")):
        file = root / name
        if not file.is_file():
            continue
        for number, line in enumerate(file.read_text("utf-8", errors="replace").splitlines(), 1):
            problems += [f"{name}:{number}: {what}" for pattern, what in SECRETS.items() if re.search(pattern, line)]
    return problems


def check_assets(root=ROOT):
    """Every asset has a source and an allowed licence. OFL-1.1 is for fonts only: it lets us share the files, with its text.
    MIT lets us share and sell too, as long as its notice goes along: `notice` names that file in this repository."""
    allowed = {"own", "CC0-1.0", "CC-BY-4.0", "public domain (US government work)"}
    problems = []
    for entry in json.loads((root / "assets/assets.json").read_text("utf-8"))["files"]:
        for field in ("path", "sha256", "size", "pack", "source", "author", "licence"):
            if not entry.get(field):
                problems.append(f"assets.json: {entry.get('path', '?')}: {field} is missing")
        font = Path(entry.get("path", "")).suffix in (".ttf", ".otf")
        if entry.get("licence") == "MIT":
            notice = root / (entry.get("notice") or "?")
            if not (notice.is_file() and "permission notice shall be included" in " ".join(notice.read_text("utf-8").split())):
                problems.append(f"assets.json: {entry.get('path', '?')}: MIT needs `notice`, a file with the whole licence text")
        elif entry.get("licence") and entry["licence"] not in (allowed | {"OFL-1.1"} if font else allowed):
            problems.append(f"assets.json: {entry.get('path', '?')}: licence {entry['licence']} is not allowed")
    return problems


# What would tie game rules or originals to one engine.
ENGINE_FILES = {".tscn", ".tres", ".gd", ".gdshader", ".godot", ".import", ".uasset", ".umap", ".uproject", ".unity", ".prefab"}
ORIGINALS = {".glb", ".gltf", ".fbx", ".png", ".exr", ".wav", ".ogg", ".ttf", ".otf"}
NOT_IN_CLIENT = {
    r"content/data": "the client must not read the content; ask the client core",
    r"@rpc\b|\bMultiplayer(API|Peer|Spawner|Synchronizer)\b|\bENetMultiplayerPeer\b": "engine multiplayer",
    r"\bDOREPLIFETIME|\bReplicated(Using)?\b|\bUFUNCTION\([^)]*\b(Server|Client|NetMulticast)\b": "engine multiplayer",
    r"\b(RigidBody3D|CharacterBody3D|VehicleBody3D|U?CharacterMovementComponent)\b": "engine physics decides movement; the client core does that",
}


def check_engine(root=ROOT):
    """The engine can be replaced: it only draws, and originals stay in common formats."""
    problems = []
    for file in sorted(root.rglob("*")):
        rel = file.relative_to(root)
        if rel.parts[0] in (".git", ".venv", "target", "docs") or not file.is_file():
            continue
        if file.suffix in ENGINE_FILES and rel.parts[0] not in ("client", "unreal"):
            problems.append(f"{rel}: engine files belong in client/ or unreal/")
        if rel.parts[0] in ("client", "unreal") and file.suffix in (".gd", ".tscn", ".rs", ".cs", ".cpp", ".h"):
            for number, line in enumerate(file.read_text("utf-8").splitlines(), 1):
                for pattern, what in NOT_IN_CLIENT.items():
                    if re.search(pattern, line):
                        problems.append(f"{rel}:{number}: {what}")
    for entry in json.loads((root / "assets/assets.json").read_text("utf-8"))["files"]:
        if Path(entry.get("path", "")).suffix.lower() not in ORIGINALS:
            problems.append(f"assets.json: {entry.get('path')}: not a format every engine imports")
    return problems


# Unreal is not the place where work is stored: its own files are made by scripts, from text.
UNREAL_BINARIES = {".uasset", ".umap", ".uexp", ".ubulk", ".uptnl", ".ucas", ".utoc", ".pak", ".upk", ".udk"}
UNREAL_OUTPUT = {"Binaries", "Intermediate", "Saved", "DerivedDataCache", "Generated"}
UNREAL_TEXT = {".h", ".hpp", ".c", ".cpp", ".mm", ".inl", ".cs", ".usf", ".ush", ".ini", ".py", ".sh", ".json",
               ".uproject", ".uplugin", ".txt", ".md", ".toml", ".csv"}
EPIC_LINE = re.compile("Copyright" + r".{0,40}\bEpic Games", re.I)
EPIC_CONTENT = re.compile(r"(^|[/_ -])(StarterContent|Megascans|Quixel|Fab|MetaHumans?|Mannequins?|LevelPrototyping|EngineContent)([/_ .-]|$)", re.I)


def check_unreal(root=ROOT):
    """Text only in unreal/, and nothing of Epic's: this repository is public. Needs no engine."""
    listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "-z"], cwd=root, capture_output=True, text=True)
    if listed.returncode:
        return ["git ls-files failed: " + listed.stderr.strip()]
    names = sorted(name for name in listed.stdout.split("\0") if name and (root / name).is_file())
    exceptions = root / "unreal/binary-files.json"
    allowed = json.loads(exceptions.read_text("utf-8")) if exceptions.is_file() else {}
    problems = [f"unreal/binary-files.json: {name}: {field} is missing" for name, entry in allowed.items()
                for field in ("owner", "why") if not entry.get(field)]
    problems += [f"unreal/binary-files.json: {name} does not exist" for name in allowed if name not in names]
    for name in names:
        path = Path(name)
        inside = path.parts[0] == "unreal"
        if path.suffix.lower() in UNREAL_BINARIES and name not in allowed:
            problems.append(f"{name}: make this with a script; if that is impossible, list it in unreal/binary-files.json with owner and why")
        if inside and UNREAL_OUTPUT & set(path.parts[:-1]):
            problems.append(f"{name}: Unreal or a script made this; it does not belong in git")
        if inside and EPIC_CONTENT.search(name):
            problems.append(f"{name}: looks like content of Epic, which may not be shared here")
        if inside and path.suffix.lower() in UNREAL_TEXT:
            for number, line in enumerate((root / name).read_text("utf-8", errors="replace").splitlines(), 1):
                if EPIC_LINE.search(line):
                    problems.append(f"{name}:{number}: a file of Epic; if a template made it, write it yourself without this line")
        if path.suffix == ".uproject":
            try:
                json.loads((root / name).read_text("utf-8"))
            except ValueError as error:
                problems.append(f"{name}: not valid JSON: {error}")
    return problems


def check_content(root=ROOT):
    """Every product can be made, nothing leads nowhere, the hours per stage hold, content/data is what content/source gives,
    and it still has all that worlds made with main may hold."""
    base = speed_base(root)
    tools = root / "tools"
    with tempfile.TemporaryDirectory() as folder:   # built in a copy, so that a check changes no file
        copy = Path(folder) / "content"
        shutil.copytree(root / "content", copy, ignore=shutil.ignore_patterns("__pycache__"))
        for name in ("tools", "docs"):
            (Path(folder) / name).symlink_to(root / name)
        design = run("sh", str(copy / "check_all.sh"), python())
        stale = [] if design else run("diff", "-rq", "-x", "__pycache__", str(root / "content"), str(copy))
        design += ["content/ is not what content/source gives; run sh content/check_all.sh and commit what it writes\n" + s for s in stale]
    return (run(python(), "-m", "unittest", "-q", "test_check_content", folder=tools / "content-format")
            + design
            + (old_worlds.check(root, base) if base else ["content: no commit of main to compare with; fetch more history"])
            + run(python(), "-m", "pytest", "-q", "tests", folder=tools / "content-checker"))


def check_proofs(root=ROOT):
    """The rules for carrying items between worlds still hold in the model."""
    proof = root / "docs/proofs/transfer-proof/check_transfer.py"
    return (run(python(), str(proof)) + run(python(), str(proof), "--broken")
            + run(python(), "-m", "pytest", "-q", ".", folder=root / "docs/proofs/crossing-model"))


def check_tools(root=ROOT):
    """The test tools themselves: test factories, and what runs around Unreal. No Rust."""
    def tests(name):
        return run(python(), "-m", "pytest", "-q", ".", folder=root / "tools" / name)
    with ThreadPoolExecutor() as pool:
        make = pool.submit(run, python(), "-m", "unittest", "discover", "-q", "-p", "test_*.py", folder=root / "unreal/Make")
        return sum(pool.map(tests, ("bigfactory", "local-ai", "unreal", "unreal-check")), make.result())


def check_bots(root=ROOT):
    """Bots play, also on the real server."""
    return run(python(), "-m", "pytest", "-q", ".", folder=root / "tools/bots")


def check_netsim(root=ROOT):
    """The bad connection. Its tests measure delays, so nothing else may run next to them."""
    return run(python(), "-m", "pytest", "-q", ".", folder=root / "tools/netsim")


def check_budget(root=ROOT):
    """The comparison of speed with main. It measures time too."""
    return run(python(), "-m", "pytest", "-q", ".", folder=root / "tools/budget")


def speed_base(root=ROOT):
    """What this change is compared with: where it left main, and on main itself the commit before."""
    def commit(*words):
        said = subprocess.run(["git", *words], cwd=root, text=True, capture_output=True)
        return "" if said.returncode else said.stdout.strip()
    left = commit("merge-base", "HEAD", "origin/main")
    return left if left and left != commit("rev-parse", "HEAD") else commit("rev-parse", "HEAD^1")


def check_speed(root=ROOT):
    """The budgets with a large factory on the real server, compared with main on the same machine.
    The night measures the four times larger test world."""
    if not Path("/proc/self/status").exists():
        print("  speed: the large factory reads its memory from Linux; GitHub runs this step", flush=True)
        return []
    base = speed_base(root)
    if not base:
        return ["speed: no commit of main to compare with; fetch more history"]
    main = root / "target/speed-main"
    # The program of every version built here is kept under the version's tree. GitHub's cache of main then holds
    # the one a pull request is compared with, and building it again took minutes of the time limit.
    built = root / "target/speed-built"
    def git(*words):
        return subprocess.run(["git", *words], cwd=root, check=True, text=True, capture_output=True).stdout.strip()
    def forget():
        subprocess.run(["git", "worktree", "remove", "--force", str(main)], cwd=root, capture_output=True)
        shutil.rmtree(main, ignore_errors=True)
        subprocess.run(["git", "worktree", "prune"], cwd=root, capture_output=True)
    def build(side, sources):
        # Two folders: in one, cargo would take the program of the other version for up to date.
        target = root / "target" / f"speed-{side}"
        return (run("cargo", "build", "--release", "--quiet", "--manifest-path", "tools/player/Cargo.toml",
                    "--target-dir", str(target), "--bin", "ff-endure", folder=sources), target / "release/ff-endure")
    forget()
    try:
        here, there = git("rev-parse", "HEAD^{tree}"), git("rev-parse", f"{base}^{{tree}}")
        # Sources that are not committed have no tree of their own, so their program is not kept.
        committed = not git("status", "--porcelain")
        problems, new = build("new", root)
        if problems:
            return problems
        built.mkdir(parents=True, exist_ok=True)
        old = built / there
        if not old.exists():
            problems = run("git", "worktree", "add", "--quiet", "--detach", str(main), base, folder=root)
            if problems:
                return problems
            problems, program = build("old", main)
            if problems:
                return problems
            shutil.copy2(program, old)
        for kept in built.iterdir():
            if kept.name not in (here, there):
                kept.unlink()
        if committed:
            shutil.copy2(new, built / here)
        served = [word for side, program in (("new", new), ("old", old))
                  for word in (f"--{side}", f"{shlex.quote(str(program))} {SERVED}")]
        budget = root / "tools/budget"
        # The server waits for its log to be on disk in every step measured. What the cache and the builds left
        # unwritten must be there first, or a tick waits for gigabytes that have nothing to do with it.
        os.sync()
        return run(python(), str(budget / "budget.py"), "--limits", str(budget / "limits.json"),
                   "--rounds", "3", "--again", "0", *served, folder=root)
    finally:
        forget()


def check_screens(root=ROOT):
    """The factory planner in the game and the content checker give the same sums."""
    return (run("cargo", "build", "-q", "-p", "ff-screens", folder=root)
            or run(python(), str(root / "crates/screens/tests/agrees_with_checker.py"), str(root / "content"),
                   str(root / "target/debug/ff-screens-standin"), folder=root))


def check_self(root=ROOT):
    return run(python(), "-m", "unittest", "-q", "test_check", folder=root / "tools/ci")


STEPS = {"files": check_files, "secrets": check_secrets, "deps": check_deps, "simulation": check_simulation, "assets": check_assets, "engine": check_engine, "unreal": check_unreal,
         "self": check_self, "lint": check_lint, "rust": check_rust, "rust-2": check_rust_2, "rust-3": check_rust_3, "rust-4": check_rust_4, "rust-client": check_rust_client, "rust-client-2": check_rust_client_2,
         "server": check_server, "server-2": check_server_2, "server-3": check_server_3, "server-4": check_server_4, "client-rust": check_client_rust, "content": check_content, "proofs": check_proofs, "tools": check_tools, "bots": check_bots, "netsim": check_netsim,
         "screens": check_screens, "budget": check_budget, "speed": check_speed}
ALONE = ("netsim", "budget", "speed")
# On one computer these follow each other, so that no more server programs run at once than on GitHub.
IN_TURN = ("server", "server-2", "server-3", "server-4")
# These read every file, take seconds, and run on every change.
ALWAYS = ("files", "secrets", "deps", "simulation", "assets", "engine", "unreal", "self")
# GitHub divides the steps over these machines, side by side. Each step is on exactly one (test_check.py).
MACHINES = {
    "quick": (*ALWAYS, "content", "proofs", "tools"),   # needs no Rust
    "lint": ("lint", "screens", "client-rust", "netsim", "budget"),
    "rust": ("rust",),
    "rust-2": ("rust-2",),
    "rust-3": ("rust-3",),
    "rust-4": ("rust-4",),
    "rust-client": ("rust-client",),
    "rust-client-2": ("rust-client-2",),
    "server": ("server",),
    "server-2": ("server-2",),
    "server-3": ("server-3",),
    "server-4": ("server-4",),
    "bots": ("bots",),
    "speed": ("speed",),
}
# What a change in these places can affect, besides ALWAYS; the first line that fits counts. Any other
# place means everything, and so does a push to main and the night. test_check.py looks for Rust that reads
# files from here.
AFFECTS = (
    (r"docs/proofs/", ("proofs",)),
    (r"docs/plan/world-art/map/", ("content",)),   # where the ore lies
    (r"docs/.*|[^/]*\.md$", ()),
    (r"assets/source/", ()),            # model scripts; nothing that is checked reads them
    (r"assets/(?!assets\.json)", ("tools",)),
    (r"unreal/Source/FFPlayer/Private/FF(Keys|PlayerController)\.cpp$", tuple(STEPS)),   # menus tests read them
    (r"unreal/(?!Data/)", ("tools",)),   # its C++ is compiled by hand before merging
    (r"world/", ("tools",)),
)
# What the whole game on the real map depends on. Machines of their own in checks.yml play it.
REAL_GAME = r"(crates|content|world|docs/plan/world-art/map|\.github)/|Cargo\.|rust-toolchain|tools/ci/check\.py$"


def affected(paths):
    """The steps that a change of these files can turn red."""
    steps = set(ALWAYS)
    for path in paths:
        fits = [more for pattern, more in AFFECTS if re.match(pattern, path)]
        steps |= set(fits[0] if fits else STEPS)
    return [name for name in STEPS if name in steps]


def changed_since(commit):
    said = subprocess.run(["git", "diff", "--name-only", "--no-renames", "-z", commit, "HEAD"], cwd=ROOT, check=True, text=True, capture_output=True)
    return list(filter(None, said.stdout.split("\0")))


def setup():
    venv.create(ROOT / ".venv", with_pip=True)
    sys.exit(subprocess.run([python(), "-m", "pip", "install", "-q", "-r",
                             str(ROOT / "tools/content-checker/requirements.txt")]).returncode)


def main(names):
    # As on GitHub (checks.yml): no debugger here, so builds are faster and smaller.
    os.environ.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
    os.environ.setdefault("CARGO_INCREMENTAL", "0")
    wanted, game = list(STEPS), True
    if "--since" in names:
        at = names.index("--since")
        changed = changed_since(names[at + 1])
        wanted, game = affected(changed), any(re.match(REAL_GAME, path) for path in changed)
        names = names[:at] + names[at + 2:]
    if names == ["--plan"]:   # for GitHub: the machines that have something to do
        print("machines=" + json.dumps([m for m, steps in MACHINES.items() if set(steps) & set(wanted)]))
        print("game=" + json.dumps(game))
        return False
    if names[:1] == ["--machine"]:
        names = [step for machine in names[1:] for step in MACHINES[machine]]
    unknown = [n for n in names if n not in STEPS]
    if unknown:
        sys.exit(f"unknown step {unknown[0]}; there are {', '.join(STEPS)}")
    start, red = time.monotonic(), []

    def timed(name):
        begin = time.monotonic()
        return name, STEPS[name](), time.monotonic() - begin

    # The steps don't depend on each other, so they run side by side, except those that measure time.
    names = [n for n in names or STEPS if n in wanted]
    with ThreadPoolExecutor() as pool:
        turns = pool.submit(lambda: [timed(n) for n in names if n in IN_TURN])
        results = list(pool.map(timed, [n for n in names if n not in ALONE + IN_TURN])) + turns.result()
    results += [timed(n) for n in names if n in ALONE]
    for name, problems, seconds in results:
        print(f"{'RED  ' if problems else 'green'} {name:<11} {seconds:6.1f} s")
        for problem in problems:
            print("      " + problem.replace("\n", "\n      "))
        red += [name] * bool(problems)
    total = time.monotonic() - start
    if total > LIMIT_SECONDS:
        red.append("time")
        print(f"RED   the fast checks took {total:.0f} s, the limit is {LIMIT_SECONDS} s")
    print(f"{'RED: ' + ', '.join(red) if red else 'all green'}, {total:.0f} s")
    return bool(red)


if __name__ == "__main__":
    if sys.argv[1:] == ["--setup"]:
        setup()
    sys.exit(main(sys.argv[1:]))

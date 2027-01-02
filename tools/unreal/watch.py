#!/usr/bin/env python3
"""Builds, films and measures day and night, on a computer that has the engine and time.

    watch.py --work FOLDER [--engine FOLDER] [--limit-gb 120]

Does one round and ends; windows/start.cmd calls it again and again, with the newest version of itself. A round is
    1. the oldest order in FOLDER/orders, a file like {"ref": "branch or commit", "steps": ["compile", "duel"]}, or
    2. the newest main, if it was not built yet, with every step below, or
    3. nothing: it waits a minute.
An order's steps are names from ROUND, or steps of its own in the same form: {"name": "roofs", "make": ["look",
"--job={jobs}/roofs", "--out={out}"], "minutes": 60}. {jobs} is FOLDER/jobs, where whoever orders leaves files first.

The models that are too large for the repository come from its branch `art` into packs/art, by themselves. Without that
branch, packs/models and packs/fighters can be filled by hand.
FOLDER/results/NAME holds result.json, a log for each step and the pictures and films; the oldest go when there are many.
FOLDER/status.json says what happens now. A file FOLDER/stop ends everything at once, and only what we started.
Ends with 0 after a round, 1 when something is wrong with the computer, 3 when it was told to stop.
"""
import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import time
import urllib.error
from pathlib import Path

import art as packs
import station

STOPPED = 3
KEEP, KEEP_GB = 40, 10
TRIES = 3
# One file of the branch `art`, as it was in one commit: what stands there never changes.
ART = "https://raw.githubusercontent.com/nicklasdiener009-debug/bbachjumper/{commit}/{file}"
# "make" is a step of unreal/make.py, "python" another program of the repository. "film": the pictures become a film.
ROUND = [
    {"name": "map", "python": ["{code}/world/build_map.py", "{map}"], "minutes": 30},
    {"name": "models", "make": ["models"], "minutes": 40, "needs": ["map"]},
    # The trees and ground by the brook, from free scans. Without them that piece is missing; nothing else waits.
    {"name": "scans", "python": ["{code}/world/unreal/scans.py"], "minutes": 60},
    {"name": "brook", "python": ["{code}/world/unreal/brook_files.py"], "minutes": 20, "needs": ["models", "scans"]},
    {"name": "library", "make": ["library"], "minutes": 40},
    {"name": "compile", "make": ["compile"], "minutes": 80, "needs": ["library"]},
    # The first time everything is new: hours, not minutes.
    {"name": "assets", "make": ["assets"], "minutes": 300, "needs": ["models", "compile"]},
    {"name": "test", "make": ["test"], "minutes": 60, "needs": ["assets"]},
    # The game the desktop icon starts: every round that gets this far brings it up to date.
    {"name": "package", "make": ["package"], "minutes": 240, "needs": ["assets"]},
    {"name": "walk", "make": ["walk", "--out={out}"], "minutes": 60, "needs": ["assets"], "film": True},
    {"name": "land", "make": ["act", "--map={map}", "--out={out}"], "minutes": 60, "needs": ["assets"], "film": True},
    {"name": "factory", "make": ["act", "--script={code}/unreal/Data/factory.json", "--out={out}"], "minutes": 60,
     "needs": ["assets"], "film": True},
    {"name": "duel", "make": ["duel", "--out={out}"], "minutes": 60, "needs": ["assets"], "film": True},
    *({"name": f"levels-{place}", "make": ["costs", "--levels", f"--place={place}", "--out={out}"], "minutes": 60,
       "needs": ["assets"]} for place in ("yard", "factory", "brook")),
]


class Stopped(Exception):
    pass


def now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def put(file, what):
    """Whole or not at all: others read these files while we write them."""
    fresh = file.with_suffix(".tmp")
    fresh.write_text(json.dumps(what, indent=2) + "\n", "utf-8")
    fresh.replace(file)


def get(file, otherwise):
    try:
        return json.loads(file.read_text("utf-8-sig"))
    except (OSError, ValueError):
        return otherwise


class Watch:
    def __init__(self, work, engine=None, limit_gb=120, repository=station.REPOSITORY, pause=2, art=ART):
        self.work, self.engine, self.limit, self.pause = work, engine, limit_gb, pause
        self.repository, self.art_file = repository, art
        self.code = work / "code"
        self.map = work / "map/world.ffmap"
        for name in ("orders", "jobs", "packs", "results", "map"):
            (work / name).mkdir(parents=True, exist_ok=True)

    def say(self, doing, **more):
        put(self.work / "status.json", {"at": now(), "doing": doing, **more})
        with open(self.work / "log.txt", "a", encoding="utf-8") as log:
            log.write(f"{now()} {doing}\n")
        print(f"{time.strftime('%H:%M')} {doing}", flush=True)

    def ask_stop(self):
        if (self.work / "stop").exists():
            raise Stopped

    def wait(self, seconds):
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            self.ask_stop()
            time.sleep(min(self.pause, seconds))

    def run(self, command, log, minutes):
        """The step's problem in words, or None."""
        env = {**os.environ, "FF_HOME": str(self.work), "FF_LIMIT_GB": str(self.limit), "PYTHONUTF8": "1",
               "CARGO_TARGET_DIR": str(self.work / "target")}
        for name in ("FF_ONLY", "FF_AREAS", "FF_STYLE", "FF_CORE", "FF_MODELS", "FF_FIGHTERS"):
            env.pop(name, None)
        env.pop("FF_PEOPLE", None)
        for name, folders in (("FF_MODELS", ("models-3", "models-4-goods", "models-4-machines")),
                              ("FF_FIGHTERS", ("fighters-1",)), ("FF_PEOPLE", ("people-1",))):
            found = [str(self.work / "packs/art" / f) for f in folders if (self.work / "packs/art" / f).is_dir()]
            by_hand = self.work / "packs" / {"FF_MODELS": "models", "FF_FIGHTERS": "fighters", "FF_PEOPLE": "people"}[name]
            if not found and by_hand.is_dir():
                found = [str(by_hand)]
            if found:
                env[name] = os.pathsep.join(found)
        if self.engine:
            env["UE_ROOT"] = str(self.engine)
        with open(log, "wb") as file:
            child = subprocess.Popen([str(part) for part in command], cwd=self.code, stdout=file, stderr=subprocess.STDOUT,
                                     stdin=subprocess.DEVNULL, env=env, start_new_session=os.name != "nt")
            until = time.monotonic() + minutes * 60
            try:
                while child.poll() is None:
                    self.ask_stop()
                    if time.monotonic() > until:
                        station.stop(child)
                        return f"stopped after {minutes} minutes"
                    time.sleep(self.pause)
            except BaseException:
                station.stop(child)
                raise
        return f"ended with code {child.returncode}" if child.returncode else None

    # What there is to do.

    def order(self):
        """(name, ref, steps, the order's file) or None."""
        for file in sorted((self.work / "orders").glob("*.json"), key=lambda f: (f.stat().st_mtime, f.name)):
            asked = get(file, None)
            try:
                return re.sub(r"[^\w-]", "-", file.stem), asked.get("ref", "origin/main"), steps_of(asked.get("steps")), file
            except (AttributeError, KeyError, TypeError, ValueError) as error:
                self.say(f"cannot read the order {file.name}: {error!r}")
                file.replace(file.with_suffix(".bad"))
        return None

    def newest(self):
        """The newest main, unless it was built or never came to an end in TRIES tries."""
        version = station.git("rev-parse", "origin/main", folder=self.code)
        seen = get(self.work / "seen.json", {})
        if seen.get(version, 0) >= TRIES:
            return None
        return f"main-{version[:7]}", version, ROUND, None

    def fetch(self):
        if not (self.code / ".git").is_dir():
            station.git("clone", "--quiet", "--single-branch", "--branch=main", "-c", "core.autocrlf=false", "-c", "core.longpaths=true", self.repository, self.code)
        # Not the branch `art`: it is replaced each time, and git would send all its 2 GB again for one changed model.
        station.git("fetch", "--quiet", "--prune", "origin", "+refs/heads/*:refs/remotes/origin/*", "^refs/heads/art", folder=self.code)
        # From before: it would keep 2 GB on the disk for ever.
        station.git("update-ref", "-d", "refs/remotes/origin/art", folder=self.code)

    def fetch_art(self):
        """Brings packs/art up to the branch `art`, file by file, see art.py."""
        found = station.git("ls-remote", "origin", "refs/heads/art", folder=self.code)
        if not found:
            return
        commit, art = found.split()[0], self.work / "packs/art"
        art.mkdir(parents=True, exist_ok=True)

        def get(part, file):
            packs.download(self.art_file.format(commit=commit, file=part), file)

        listed = art / f"manifest-{commit}"
        if not listed.exists():
            fresh = art / "manifest.new"
            with open(fresh, "wb") as file:
                get("manifest", file)
            for old in art.glob("manifest-*"):
                old.unlink()
            fresh.replace(listed)
        packs.update(art, listed.read_text("utf-8"), get, self.say)

    def art(self):
        art = self.work / "packs/art"
        # The abbey's models lie where the game looks for them.
        if (art / "abbey-models").is_dir():
            shutil.copytree(art / "abbey-models", self.code / "unreal/Data/Made/abbey", dirs_exist_ok=True)

    def ready(self):
        """Whether the engine is there and whole. While it is still being installed, the disk keeps filling."""
        if self.engine is None:
            return True
        if not any((self.engine / "Engine/Binaries").glob("*/UnrealEditor-Cmd*")):
            self.say("waiting for Unreal to be installed")
            return False
        done = self.work / "engine-is-whole"
        if not done.exists():
            self.say("Unreal is there; making sure that it is whole")
            free = shutil.disk_usage(self.engine).free
            self.wait(600)
            if abs(shutil.disk_usage(self.engine).free - free) > 100e6:
                return False
            done.touch()
        return True

    # Doing it.

    def round(self, name, ref, steps, build):
        out = self.work / "results" / name
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir(parents=True)
        self.say(f"begins {name}")
        ref = ref if "/" not in ref or ref.startswith("origin/") else f"origin/{ref}"
        station.git("checkout", "--quiet", "--force", "--detach", ref, folder=self.code)
        version = station.git("rev-parse", "HEAD", folder=self.code)
        result = {"name": name, "version": version, "machine": f"{platform.system()} {platform.machine()}", "start": now(),
                  "engine": station.engine_version(self.engine) if self.engine else "unknown",
                  "steps": {step["name"]: {"state": "not run"} for step in steps}}
        states = result["steps"]
        try:
            self.art()
            for step in steps:
                state = states[step["name"]]
                missing = [need for need in step.get("needs", ()) if need in states and states[need]["state"] != "passed"]
                if missing:
                    state["why"] = f"{missing[0]} did not pass"
                    continue
                self.say(f"{name}: {step['name']}", name=name, step=step["name"], steps=states)
                state["state"] = "running"
                put(out / "result.json", result)
                begin = time.monotonic()
                problem = self.step(step, out)
                state.update(state="failed" if problem else "passed", seconds=round(time.monotonic() - begin))
                if problem:
                    state["why"] = problem
                put(out / "result.json", result)
            result["end"] = now()
        finally:
            put(out / "result.json", result)
        good = sum(state["state"] == "passed" for state in states.values())
        self.say(f"finished {name}: {good} of {len(states)} steps passed", name=name, steps=states)
        if build:
            build.unlink(missing_ok=True)
        return result

    def step(self, step, out):
        name = step["name"]
        if name == "map" and self.map_is_right():
            (out / "map.log").write_text("the map is there already\n", "utf-8")
            return None
        self.tidy()
        target = out / name
        words = {"code": self.code, "map": self.map, "out": target, "jobs": self.work / "jobs"}
        command = [re.sub(r"\{(\w+)\}", lambda found: str(words[found[1]]), part) for part in step.get("make") or step["python"]]
        if "make" in step:
            command = [self.code / "unreal/make.py", *command]
        problem = self.run([sys.executable, *command], out / f"{name}.log", step["minutes"])
        kept = self.code / "unreal/Saved/Logs/FactoryFighter.log"
        if target.exists() and kept.exists():
            shutil.copyfile(kept, out / f"{name}-unreal.log")
        if name == "map" and not problem:
            if not self.map_is_right():
                return "the map is not the one that everybody uses, see world/map.json"
        if step.get("film"):
            problem = problem or self.film(target, out / f"{name}-ffmpeg.log")
            # The single pictures are gigabytes; the film and its sheet say the same.
            for picture in target.glob("[0-9]*.*"):
                picture.unlink()
            # And the ones from before the walk began, which the engine leaves where it drew them.
            shutil.rmtree(self.code / "unreal/Saved/Screenshots", ignore_errors=True)
        return problem

    def map_is_right(self):
        """The one map lies outside the checkout, and make.py looks for it in there."""
        wanted = get(self.code / "world/map.json", {}).get("sha256")
        if not self.map.exists() or hashlib.sha256(self.map.read_bytes()).hexdigest() != wanted:
            return False
        place = self.code / "client/world/maps/world.ffmap"
        place.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(self.map, place)
        # Its boxes and the models that draw them lie beside it.
        for suffix in (".ffblocks", ".ffmodels"):
            if self.map.with_suffix(suffix).exists():
                shutil.copyfile(self.map.with_suffix(suffix), place.with_suffix(suffix))
        return True

    def film(self, target, log):
        pictures = sorted(target.glob("[0-9]*.*"))
        if not pictures:
            return "no pictures were made"
        import imageio_ffmpeg
        start = [imageio_ffmpeg.get_ffmpeg_exe(), "-v", "error", "-y", "-framerate", "30", "-i", target / f"%05d{pictures[0].suffix}"]
        return (self.run([*start, "-c:v", "libx264", "-preset", "fast", "-crf", "24", "-maxrate", "8M", "-bufsize", "16M", "-pix_fmt", "yuv420p",
                          "-movflags", "+faststart", target / "film.mp4"], log, 20)
                or self.run([*start, "-vf", "select='not(mod(n,60))',scale=640:-1,tile=3x5", "-frames:v", "1", target / "sheet.jpg"], log, 10)
                or self.run([*start, "-vf", "select='not(mod(n,150))'", "-fps_mode", "vfr", "-q:v", "2", target / "still-%02d.jpg"], log, 10))

    def tidy(self):
        """Keeps us within our room: old results first, then what is only made again."""
        size = unreal_make().size
        old = sorted((self.work / "results").iterdir(), key=lambda f: f.stat().st_mtime, reverse=True)
        total = 0
        for number, folder in enumerate(old):
            total += size(folder)
            if number and (number >= KEEP or total > KEEP_GB * 1e9):
                shutil.rmtree(folder, ignore_errors=True)
        # Never the step's own room: make.py stops at the limit itself.
        for spare in (self.work / "target", self.code / "unreal/Intermediate", self.work / "Cache"):
            if size(self.work) < 0.85 * self.limit * 1e9:
                return
            self.say(f"makes room: {spare.name}")
            shutil.rmtree(spare, ignore_errors=True)

    def once(self):
        try:
            self.ask_stop()
            if not self.ready():
                self.wait(60)
                return 0
            try:
                self.fetch()
                self.fetch_art()
            except (subprocess.CalledProcessError, urllib.error.URLError, TimeoutError, ConnectionError) as error:
                self.say(f"no way to GitHub, tries again: {(getattr(error, 'stderr', None) or str(error)).strip()[-200:]}")
                self.wait(300)
                return 0
            todo = self.order() or self.newest()
            if not todo:
                put(self.work / "status.json", {"at": now(), "doing": "waiting for a new version"})
                self.wait(60)
                return 0
            name, ref, steps, build = todo
            seen = get(self.work / "seen.json", {})
            key = f"order {build.name}" if build else ref
            seen[key] = seen.get(key, 0) + 1
            put(self.work / "seen.json", seen)
            if build and seen[key] > TRIES:
                self.say(f"gives up the order {build.name}")
                build.replace(build.with_suffix(".bad"))
                return 0
            try:
                self.round(name, ref, steps, build)
            except subprocess.CalledProcessError as error:
                self.say(f"cannot get {ref}: {(error.stderr or '').strip()[-200:]}")
                self.wait(60)
                return 0
            except Stopped:
                # Somebody wanted the computer; that says nothing about this version.
                put(self.work / "seen.json", {**seen, key: seen[key] - 1})
                raise
            # It came to an end, good or bad: the same version would end the same way.
            seen = get(self.work / "seen.json", {})
            if build:
                seen.pop(key, None)
            else:
                seen[key] = TRIES
            put(self.work / "seen.json", seen)
            return 0
        except (Stopped, KeyboardInterrupt):
            self.say("stopped")
            return STOPPED
        except Exception as error:
            # Whoever reads the status from afar must see it; the window shows where it came from.
            self.say(f"something is wrong here: {error!r}")
            raise


def unreal_make():
    """unreal/make.py as a module, for how it counts room."""
    import importlib.util
    spec = importlib.util.spec_from_file_location("unreal_make", Path(__file__).resolve().parents[2] / "unreal/make.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def steps_of(asked):
    """An order's steps, each a name from ROUND or a step of its own. Without any: all of ROUND."""
    known = {step["name"]: step for step in ROUND}
    steps = [known[one] if isinstance(one, str) else {"minutes": 60, **one} for one in asked or known]
    for step in steps:
        if not re.fullmatch(r"[\w-]+", step["name"]) or ("make" in step) == ("python" in step):
            raise ValueError(f"step {step['name']!r}")
    return steps


def lock(work):
    """Only one at a time. The system lets go of it when we end, however that happens."""
    file = open(work / "lock", "a+")
    try:
        if os.name == "nt":
            import msvcrt
            file.seek(0)
            msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(file, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        return None
    return file


def windows_manners():
    """The computer doesn't fall asleep while we run, a crash leaves no box that waits for a click, and whatever we
    started ends with us, also when somebody closes the window."""
    if os.name != "nt":
        return
    import ctypes
    from ctypes import wintypes
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.SetThreadExecutionState(0x80000001)  # ES_CONTINUOUS | ES_SYSTEM_REQUIRED
    kernel.SetErrorMode(0x0003)                 # SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX; the children inherit it

    class Limits(ctypes.Structure):             # JOBOBJECT_EXTENDED_LIMIT_INFORMATION
        _fields_ = [("times", ctypes.c_int64 * 2), ("flags", wintypes.DWORD), ("sizes", ctypes.c_size_t * 2), ("processes", wintypes.DWORD),
                    ("affinity", ctypes.c_size_t), ("classes", wintypes.DWORD * 2), ("io", ctypes.c_uint64 * 6), ("memory", ctypes.c_size_t * 4)]
    kernel.CreateJobObjectW.restype = kernel.GetCurrentProcess.restype = wintypes.HANDLE
    kernel.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
    kernel.SetInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    limits = Limits(flags=0x2000)               # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE; the handle closes when we end
    job = kernel.CreateJobObjectW(None, None)
    if not (kernel.SetInformationJobObject(job, 9, ctypes.byref(limits), ctypes.sizeof(limits))
            and kernel.AssignProcessToJobObject(job, kernel.GetCurrentProcess())):
        print(f"what we start may outlive us: error {ctypes.get_last_error()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--engine", type=Path)
    parser.add_argument("--limit-gb", type=int, default=120)
    words = parser.parse_args()
    work = words.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    held = lock(work)
    if not held:
        print("It is already running in another window.")
        return STOPPED
    windows_manners()
    return Watch(work, words.engine, words.limit_gb).once()


if __name__ == "__main__":
    sys.exit(main())

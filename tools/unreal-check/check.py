#!/usr/bin/env python3
"""Judges the Unreal version of the game: does it start, does the yard load, can you walk, how long is a frame.

    python3 tools/unreal-check/check.py --project unreal --engine "<folder with Engine in it>" --out <folder>
        [--no-frames]    leave out the part that opens a window

Runs after unreal/make.py library, compile and assets. Leaves in --out: checks.json, which is all that others read,
and the logs. Each check is "passed", "failed" or "not measured", with a reason. Exit code 0 only if none failed.
What could not be measured is never called passed.
"""
import argparse
import importlib.util
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

MAP = "/Game/Made/Maps/Yard"
# name in checks.json -> the test in unreal/Source/FFTests
TESTS = {"library plays": "FactoryFighter.Game.LibraryPlays", "yard loads": "FactoryFighter.Game.YardLoads",
         "walks": "FactoryFighter.Game.Walks", "builds": "FactoryFighter.Game.Builds",
         "key changes": "FactoryFighter.Game.KeyChanges"}
MINUTES = 15
WARM_UP_S = 4            # of the fixed walk: loading and first pictures
LEAST_FRAMES = 600
# docs/plan/QUALITY.md, for a middle-class PC.
MIDDLE_MS, SLOWEST_MS = 16.6, 25.0
# Lines of a log that mean something of ours is broken, whatever the tests say.
BROKEN = re.compile(r"Log(FF\w*|Python|Material|StaticMesh|Streaming|Linker|UObjectGlobals|Temp): Error: (.*)|(Fatal error.*)|(Assertion failed.*)")


def judged(state, why=None, **numbers):
    return {"state": state, **({"why": why} if why else {}), **numbers}


def read_report(file):
    """{full test name: (state, what went wrong)} from the engine's own report."""
    found = json.loads(file.read_text("utf-8-sig"))
    result = {}
    for test in found.get("tests", []):
        errors = [e["event"]["message"] for e in test.get("entries", []) if e.get("event", {}).get("type") == "Error"]
        result[test["fullTestPath"]] = test.get("state"), "; ".join(errors)[:500]
    return result


def judge_tests(report, ended):
    """One entry for each of our tests. A test that did not run is a failure: silence must not look like success."""
    if not report.exists():
        return {name: judged("failed", f"no report: {ended}") for name in TESTS}
    try:
        found = read_report(report)
    except (ValueError, KeyError, TypeError) as error:
        return {name: judged("failed", f"the report can't be read: {error!r}") for name in TESTS}
    checks = {}
    for name in dict.fromkeys([*TESTS, *(n for n in found if n not in TESTS.values())]):
        state, errors = found.get(TESTS.get(name, name), (None, ""))
        if state == "Success" and not errors:
            checks[name] = judged("passed")
        else:
            checks[name] = judged("failed", errors or ("the test did not run" if state is None else f"ended as {state}"))
    return checks


def judge_log(text):
    lines = list(dict.fromkeys(next(filter(None, m.groups()[1:])).strip()[:200] for m in BROKEN.finditer(text)))
    if not text.strip():
        return judged("failed", "the log is empty")
    return judged("failed", f"{len(lines)} errors in the log: " + "; ".join(lines[:5])) if lines else judged("passed")


def part(values, share):
    values = sorted(values)
    return values[min(len(values) - 1, int(share * len(values)))]


def judge_frames(file, graphics_card):
    """The budget holds for a real graphics card only."""
    if not file.exists():
        return judged("failed", "the game left no times")
    names, *rows = (line.split(",") for line in file.read_text("utf-8").splitlines())
    passed_ms, frames = 0, []
    for row in rows:
        row = tuple(map(float, row))
        passed_ms += row[0]
        if passed_ms > WARM_UP_S * 1000:
            frames.append(row)
    if len(frames) < LEAST_FRAMES:
        return judged("failed", f"only {len(frames)} frames after the warm-up")
    whole, *others = zip(*frames)
    parts = {name: round(part(times, .5), 2) for name, times in zip(names[1:], others)}
    numbers = {"frames": len(frames), "middle_ms": round(part(whole, .5), 2), "slowest_1_pct_ms": round(part(whole, .99), 2),
               "longest_ms": round(max(whole), 2), **parts}
    if not graphics_card:
        return judged("not measured", "no real graphics card, so the times say nothing about players", **numbers)
    slow = numbers["middle_ms"] > MIDDLE_MS or numbers["slowest_1_pct_ms"] > SLOWEST_MS
    why = f"the limit is {MIDDLE_MS} ms in the middle and {SLOWEST_MS} ms for 99 of 100; most time goes to {max(parts, key=parts.get)}" if slow else None
    return judged("failed" if slow else "passed", why, **numbers)


def editor(engine):
    """The program that runs without a window comes first; some engines have only one."""
    folder = engine / "Engine/Binaries" / {"Darwin": "Mac", "Windows": "Win64", "Linux": "Linux"}[platform.system()]
    for name in ("UnrealEditor-Cmd", "UnrealEditor.app/Contents/MacOS/UnrealEditor", "UnrealEditor-Cmd.exe"):
        if (folder / name).exists():
            return folder / name
    sys.exit(f"no editor in {folder}")


def run(command, log, minutes):
    """How it ended, in words. The words go into the reasons; nothing is judged by them."""
    with open(log, "wb") as file:
        process = subprocess.Popen([str(c) for c in command], stdout=file, stderr=subprocess.STDOUT)
        try:
            return f"the program ended with code {process.wait(minutes * 60)}"
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
            return f"stopped after {minutes} minutes"


def more_options():
    """On a shared computer the engine's cache stays in our folder, as in unreal/make.py."""
    home = os.environ.get("FF_HOME")
    return [f"-ZenDataPath={Path(home).resolve() / 'Cache'}"] if home else []


def no_room(project):
    """Why the engine must not start now, or None. On a shared computer (FF_HOME is set) unreal/make.py knows
    the rule and waits until there is enough free memory beside what the owner is doing."""
    if "FF_HOME" not in os.environ:
        return None
    try:
        spec = importlib.util.spec_from_file_location("unreal_make", project / "make.py")
        make = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(make)
        make.room()
    except SystemExit as stopped:
        return str(stopped.code)
    except Exception as error:               # not knowing is no permission
        return f"the rule about free memory can't be asked: {error!r}"
    return None


def settings(project, out):
    """A fresh copy of our own levels for every run. The game writes its settings when it ends, so without this
    a check would measure whatever the last run, or the player, had set."""
    own = project / "Config/DefaultGameUserSettings.ini"
    if not own.exists():
        return []
    shutil.copyfile(own, out / "settings.ini")
    return [f"-GameUserSettingsINI={out / 'settings.ini'}"]


def check(project, engine, out, frames=True, graphics_card=platform.system() == "Darwin", minutes=MINUTES):
    if out.exists():
        for old in ("report", "tests.log", "frames.log", "frames.csv", "settings.ini", "checks.json"):
            shutil.rmtree(out / old) if (out / old).is_dir() else (out / old).unlink(missing_ok=True)
    out.mkdir(parents=True, exist_ok=True)
    result = {"format": 1, "machine": f"{platform.system()} {platform.machine()}",
              "start": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "checks": {}}
    start = [editor(engine), project / "FactoryFighter.uproject", MAP, "-game", "-unattended", "-nosplash", "-nopause",
             "-nosound", "-stdout", "-FullStdOutLogOutput", *more_options()]
    if why := no_room(project):
        result["checks"] = {name: judged("not measured", why) for name in (*TESTS, "nothing broken in the log", "frame time")}
        return written(result, out)
    # Out of sight, but drawn: without a picture the menus stand still and wait for nothing.
    ended = run([*start, *settings(project, out), "-RenderOffScreen", "-windowed", "-ResX=1280", "-ResY=720", "-ExecCmds=Automation RunTests FactoryFighter;Quit", f"-ReportExportPath={out / 'report'}"],
                out / "tests.log", minutes)
    result["checks"] = judge_tests(out / "report/index.json", ended)
    result["checks"]["nothing broken in the log"] = judge_log((out / "tests.log").read_text("utf-8", "replace"))
    if not frames:
        result["checks"]["frame time"] = judged("not measured", "left out")
    elif any(result["checks"][name]["state"] != "passed" for name in TESTS):
        result["checks"]["frame time"] = judged("not measured", "the game has to work first")
    elif why := no_room(project):
        result["checks"]["frame time"] = judged("not measured", why)
    else:
        run([*start, *settings(project, out), "-FFWalk", f"-FFMeasure={out / 'frames.csv'}", "-windowed", "-ResX=1920", "-ResY=1080",
             "-ExecCmds=r.VSync 0,t.MaxFPS 0"], out / "frames.log", minutes)
        result["checks"]["frame time"] = judge_frames(out / "frames.csv", graphics_card)
    return written(result, out)


def written(result, out):
    (out / "checks.json").write_text(json.dumps(result, indent=2) + "\n", "utf-8")
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--project", type=Path, required=True)
    p.add_argument("--engine", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--no-frames", action="store_true")
    a = p.parse_args()
    result = check(a.project.resolve(), a.engine.expanduser(), a.out.resolve(), not a.no_frames)
    print(json.dumps(result, indent=2))
    return any(c["state"] == "failed" for c in result["checks"].values())


if __name__ == "__main__":
    sys.exit(main())

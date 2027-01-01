"""The day and night round, with a small repository and small programs in place of the engine."""
import hashlib
import io
import json
import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

import pytest

import play
import station
import art
import watch

MAKE = """import os, pathlib, sys
words = dict(w[2:].split("=", 1) for w in sys.argv[2:] if "=" in w)
if sys.argv[1] == os.environ.get("BREAKS"):
    sys.exit(3)
if sys.argv[1] == "sleeps":
    import time; print("asleep", flush=True); time.sleep(60)
if "out" in words:
    out = pathlib.Path(words["out"]); out.mkdir(parents=True)
    (out / "00000.png").write_bytes(b"x"); (out / "said.txt").write_text(os.environ["FF_HOME"] + os.environ.get("FF_MODELS", ""))
"""


@pytest.fixture
def place(tmp_path, monkeypatch):
    source = tmp_path / "source"
    (source / "unreal").mkdir(parents=True)
    (source / "world").mkdir()
    (source / "unreal/make.py").write_text(MAKE)
    (source / "world/unreal").mkdir()
    for name in ("scans.py", "brook_files.py"):
        (source / "world/unreal" / name).write_text("")
    (source / "world/build_map.py").write_text("import sys; open(sys.argv[1], 'wb').write(b'land')")
    (source / "world/map.json").write_text(json.dumps({"sha256": hashlib.sha256(b"land").hexdigest()}))
    subprocess.run(["git", "init", "-q", "-b", "main"], cwd=source, check=True)

    def commit():
        for words in (["add", "."], ["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "a"]):
            subprocess.run(["git", *words], cwd=source, check=True)
        return station.git("rev-parse", "HEAD", folder=source)

    one = watch.Watch(tmp_path / "work", repository=str(source), pause=0.05, art=(tmp_path / "art").as_uri() + "/{commit}/{file}")
    one.commit, one.first, one.source = commit, commit(), source
    monkeypatch.setattr(one, "wait", lambda seconds: one.ask_stop())
    monkeypatch.setattr(one, "film", lambda target, log: None if list(target.glob("*.png")) else "no pictures were made")
    return one


def result(one, name):
    return json.loads((one.work / "results" / name / "result.json").read_text())


def test_a_new_main_is_built_once(place):
    assert place.once() == 0
    name = f"main-{place.first[:7]}"
    found = result(place, name)
    assert found["version"] == place.first and {s["state"] for s in found["steps"].values()} == {"passed"}
    assert (place.code / "client/world/maps/world.ffmap").read_bytes() == b"land"
    assert not list((place.work / "results" / name / "walk").glob("*.png")), "the single pictures stay behind"
    (place.work / "results" / name / "result.json").unlink()
    assert place.once() == 0 and not (place.work / "results" / name / "result.json").exists()
    second = place.commit()
    assert place.once() == 0 and result(place, f"main-{second[:7]}")["version"] == second


def test_after_a_failure_only_what_needs_it_is_left_out(place, monkeypatch):
    monkeypatch.setenv("BREAKS", "walk")
    place.once()
    states = {name: step["state"] for name, step in result(place, f"main-{place.first[:7]}")["steps"].items()}
    assert states.pop("walk") == "failed" and set(states.values()) == {"passed"}


def test_orders_come_first_and_go_when_done(place):
    (place.work / "packs/models").mkdir()
    order = place.work / "orders/roofs.json"
    order.write_text(json.dumps({"ref": place.first, "steps": [{"name": "roofs", "make": ["look", "--job={jobs}/roofs", "--out={out}"]}]}))
    assert place.once() == 0 and not order.exists()
    assert list(result(place, "roofs")["steps"]) == ["roofs"]
    said = (place.work / "results/roofs/roofs/said.txt").read_text()
    assert said == str(place.work) + str(place.work / "packs/models")
    assert list((place.work / "results").iterdir()) == [place.work / "results/roofs"], "main comes after it"


@pytest.mark.parametrize("text", ["{", "[]", '{"steps": ["nonsense"]}', '{"steps": [{"name": "../x", "make": ["walk"]}]}', '{"steps": [{"name": "x"}]}'])
def test_a_bad_order_is_put_aside(place, text):
    (place.work / "orders/bad.json").write_text(text)
    assert place.once() == 0
    assert (place.work / "orders/bad.bad").exists() and result(place, f"main-{place.first[:7]}")


def test_an_order_for_a_branch_that_does_not_exist_is_given_up(place):
    (place.work / "orders/gone.json").write_text('{"ref": "gone/away", "steps": ["compile"]}')
    for _ in range(watch.TRIES + 1):
        assert place.once() == 0
    assert (place.work / "orders/gone.bad").exists()


def test_stop_ends_a_step_at_once(place):
    (place.work / "orders/long.json").write_text(json.dumps({"steps": [{"name": "long", "make": ["sleeps"]}]}))
    child = []
    real = station.stop

    def ask_stop():
        log = place.work / "results/long/long.log"
        if log.exists() and "asleep" in log.read_text():
            raise watch.Stopped
    place.ask_stop = ask_stop
    station.stop = lambda process: (child.append(process), real(process))
    try:
        assert place.once() == watch.STOPPED
    finally:
        station.stop = real
    assert child[0].returncode is not None
    assert json.loads((place.work / "status.json").read_text())["doing"] == "stopped"
    assert (place.work / "orders/long.json").exists() and set(json.loads((place.work / "seen.json").read_text()).values()) == {0}


def test_old_results_go_when_there_are_many(place, monkeypatch):
    monkeypatch.setattr(watch, "KEEP", 3)
    for number in range(6):
        folder = place.work / "results" / f"old-{number}"
        folder.mkdir()
        os.utime(folder, (number, number))
    place.tidy()
    assert sorted(f.name for f in (place.work / "results").iterdir()) == ["old-3", "old-4", "old-5"]


def test_room_is_made_only_from_what_is_made_again(place):
    for name in ("target", "Cache", "packs/models"):
        (place.work / name).mkdir(parents=True)
        (place.work / name / "file").write_bytes(b"x" * 100_000)
    place.limit = 0.0001
    place.tidy()
    assert not (place.work / "target").exists() and not (place.work / "Cache").exists() and (place.work / "packs/models/file").exists()


def test_only_one_at_a_time(tmp_path):
    held = watch.lock(tmp_path)
    program = f"import sys; sys.path.insert(0, {os.path.dirname(watch.__file__)!r}); import watch, pathlib; sys.exit(watch.lock(pathlib.Path({str(tmp_path)!r})) is None)"
    assert subprocess.run([sys.executable, "-c", program]).returncode == 1
    held.close()
    assert subprocess.run([sys.executable, "-c", program]).returncode == 0


def test_play_ends_the_round_and_starts_the_game(tmp_path):
    work = tmp_path / "work"
    (work / "code/unreal/Content/Made/Maps").mkdir(parents=True)
    (work / "code/unreal/make.py").write_text(
        "import os, pathlib, sys\nwith open(pathlib.Path(os.environ['FF_HOME']) / 'ran', 'a') as f:\n"
        "    f.write(' '.join(sys.argv[1:]) + ' ' + os.environ['UE_ROOT'] + os.linesep)\n")
    (work / "engine.txt").write_text("engine\n")
    assert play.play(work) == 1 and not (work / "ran").exists(), "nothing was built yet"
    (work / "code/unreal/Content/Made/Maps/Yard.umap").write_bytes(b"x")
    assert play.play(work) == 0 and (work / "stop").exists()
    assert (work / "ran").read_text().split("\n")[:2] == ["library compile engine", "play engine"]


def test_packaging_keeps_the_newest_two_builds(tmp_path, monkeypatch):
    make = watch.unreal_make()
    monkeypatch.setenv("FF_HOME", str(tmp_path))
    monkeypatch.setattr(make, "SYSTEM", "Linux")
    monkeypatch.setattr(make, "engine", lambda: tmp_path)
    monkeypatch.setattr(make, "run", lambda *command: next(
        Path(c.split("=", 1)[1]) for c in map(str, command) if c.startswith("-archivedirectory=")).mkdir(parents=True))
    for name in ("20000101-000000-a", "20000102-000000-b"):
        (tmp_path / "game" / name).mkdir(parents=True)
    make.package()
    left = sorted(f.name for f in (tmp_path / "game").iterdir())
    assert len(left) == 2 and left[0] == "20000102-000000-b"


def test_the_art_branch_fills_the_packs(place, tmp_path, monkeypatch):
    packed = tmp_path / "one.zip"
    with zipfile.ZipFile(packed, "w") as inside:
        inside.writestr("a.glb", "model")
    data = packed.read_bytes()
    source = place.source
    for words in (["checkout", "-q", "--orphan", "art"], ["rm", "-rqf", "."]):
        subprocess.run(["git", *words], cwd=source, check=True)
    (source / "p0").write_bytes(data[:10])
    (source / "p1").write_bytes(data[10:])
    (source / "manifest").write_text(f"models-3 {hashlib.sha256(data).hexdigest()} p0 p1\n")
    commit = place.commit()
    served = tmp_path / "art" / commit
    shutil.copytree(source, served, ignore=shutil.ignore_patterns(".git"))
    subprocess.run(["git", "checkout", "-q", "main"], cwd=source, check=True)
    (served / "p1").rename(served / "late")
    monkeypatch.setattr(art.time, "sleep", lambda seconds: None)
    assert place.once() == 0 and not (place.work / "packs/art/models-3").exists(), "the line dropped: no round yet"
    assert not list((place.work / "results").iterdir())
    (served / "late").rename(served / "p1")
    assert place.once() == 0
    assert (place.work / "packs/art/models-3/a.glb").read_text() == "model"
    assert list((place.work / "results").iterdir())
    assert "origin/art" not in station.git("branch", "-r", folder=place.code), "git itself never fetches the packs"


def test_a_shared_folder_gets_only_what_changed(tmp_path):
    zips, asked = {}, []

    def pack(files):
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w") as inside:
            for name, text in files.items():
                inside.writestr(zipfile.ZipInfo(name), text)
        data = buffer.getvalue()
        sha = hashlib.sha256(data).hexdigest()
        zips[sha] = data
        return sha

    def bring(*lines):
        asked.clear()
        art.update(tmp_path, "\n".join(f"{name} {sha} {sha}" for name, sha in lines),
                   lambda part, file: (asked.append(part), file.write(zips[part])), lambda text: None)
        return {f.name: f.read_text() for f in (tmp_path / "models").iterdir()}

    whole = pack({"a": "1", "gone": "1"})
    assert bring(("models", whole)) == {"a": "1", "gone": "1"}
    one, two = pack({"a": "2"}), pack({"b": "2", "moves": "2"})
    assert bring(("models+00", one), ("models+01", two)) == {"a": "2", "b": "2", "moves": "2"}
    assert bring(("models+00", one), ("models+01", two)) and not asked
    # One file moves to another pack and one goes: only the changed packs are fetched, and nothing old stays.
    more, less = pack({"a": "2", "moves": "3"}), pack({"b": "2"})
    assert bring(("models+00", more), ("models+01", less)) == {"a": "2", "b": "2", "moves": "3"}
    assert bring(("models+00", more)) == {"a": "2", "moves": "3"} and not asked
    # A damaged pack leaves the set as it was.
    zips["0" * 64] = b"broken"
    assert bring(("models+00", "0" * 64)) == {"a": "2", "moves": "3"}
    assert bring(("models", whole)) == {"a": "1", "gone": "1"}

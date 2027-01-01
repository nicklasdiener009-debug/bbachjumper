#!/usr/bin/env python3
"""Everything the Unreal project needs, in order. The same command for people and the build station.

    python3 unreal/make.py                  everything up to `assets`, for a first start
    python3 unreal/make.py library compile  only these steps
    python3 unreal/make.py walk --out=FOLDER            the fixed walk as single pictures
    python3 unreal/make.py pictures --out=FOLDER        its eight fixed moments

Steps:
    models    our models and pictures, without Unreal (needs numpy, scipy and Pillow)
    library   the Rust library, into unreal/Library
    compile   the C++ modules
    assets    materials, meshes and levels, with every area's script in Make/
    test      the automatic tests named FactoryFighter
    walk, pictures, editor
    package   the game as one program, and the icon for it on the desktop (Windows)
    play      the game itself, for a person: the main menu, their own worlds and settings, on the real land.
              --script=FILE --out=FOLDER films it instead: past the menu into a new world of its own, in Saved/Runs; --screens saves a few pictures
              with the menus and the bar on them instead of a film
    menu      the main menu with its factory behind it; --map=FILE for real land, --out=FOLDER films it
    look      models in the light of the game: --job=FOLDER --out=FOLDER, see Make/stage.py
    land      pictures of a level of land without the rest of the game: --out=FOLDER [--level=/Game/Made/Brook/L_Brook];
              --fast takes them as the game itself draws, to see how long a picture takes;
              --set=NAME=VALUE,... changes single settings on top, to see what each costs
    route     how long every picture takes while a player walks, turns, opens the bag and builds, with the slowest ones:
              --out=FOLDER --levels=high,middle --runs=2, see Data/routes.json; about a minute and a half a way
    costs     what takes the time in a picture, setting by setting: --place=brook, yard, hearths, factory,
              or stage with --job=FOLDER, a folder as for look; --views=NAME,NAME takes only those;
              --out=FOLDER, see Data/costs.json. About five minutes a view;
              --compare measures the few whole sets of settings there instead, in turn and walking, about two minutes a view;
              --levels does the same with low, middle and high of Data/quality.json, and says which reaches 60 here
              --steps goes from the usual level to a dearer one, a thing at a time ("steps" in Data/costs.json)
              --game=PROGRAM measures in a packaged game, as people play it, and not in the editor
              --size=2560x1440 draws for another screen; --weather=hour=0,rain=1 at night or in the rain, as for act
    looks     waits for such folders in FF_HOME/looks/in and leaves the pictures in FF_HOME/looks/out

    space     how much room we take, and stops when it is too much

The engine is found by itself; --engine=<folder with Engine in it>, or UE_ROOT, says it outright.
FF_CORE=<another checkout> takes the Rust library from there.
FF_HOME=<folder> is where everything of ours lives on a shared computer: `space` measures it
before each compile and each run of the editor (FF_LIMIT_GB, 20 if nothing is said). There we also wait for free memory, and take
fewer cores while somebody else's editor is open. We never stop a program that we did not start.
"""
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
PROJECT = HERE / "FactoryFighter.uproject"
# Windows reads text files in its own old encoding unless told: so for every Python that we start.
os.environ.setdefault("PYTHONUTF8", "1")
SYSTEM = {"Darwin": "Mac", "Windows": "Win64", "Linux": "Linux"}[platform.system()]
# On a computer that belongs to somebody. First guesses; FF_LIMIT_GB sets another limit where there is more room.
LIMIT_GB = int(os.environ.get("FF_LIMIT_GB", 20))
FREE_GB = 60
# Our editor and compiler start only with this much memory free, in percent, and wait for it this long.
FREE_MEMORY = 25
WAIT_MINUTES = 20
# How `look` draws. The game itself uses the cheaper levels of Config/DefaultGameUserSettings.ini.
BEST = ["r.ScreenPercentage=100", "r.Shadow.Virtual.Enable=1", "r.TextureStreaming=0", "sg.GlobalIlluminationQuality=3",
        "sg.ReflectionQuality=3", "sg.ShadowQuality=3", "sg.TextureQuality=3", "sg.PostProcessQuality=3", "sg.AntiAliasingQuality=3"]
FIRST = ["models", "library", "compile", "assets"]


def stop(text):
    sys.exit(f"make.py: {text}")


def run(*command, **more):
    print("$", " ".join(map(str, command)), flush=True)
    if subprocess.run([str(c) for c in command], **more).returncode:
        stop(f"{Path(str(command[0])).name} failed")


def engine():
    """The folder of the engine whose version the project asks for."""
    for word in sys.argv[1:]:
        if word.startswith("--engine="):
            os.environ["UE_ROOT"] = word[9:]
    wanted = json.loads(PROJECT.read_text("utf-8"))["EngineAssociation"]
    places = [os.environ["UE_ROOT"]] if "UE_ROOT" in os.environ else [
        Path("/Users/Shared") / "Epic Games" / f"UE_{wanted}", f"/opt/UE_{wanted}",
        f"C:/Program Files/Epic Games/UE_{wanted}"]
    for place in map(Path, places):
        file = place / "Engine/Build/Build.version"
        if file.exists():
            v = json.loads(file.read_text("utf-8"))
            if f"{v['MajorVersion']}.{v['MinorVersion']}" != wanted:
                stop(f"{place} is version {v['MajorVersion']}.{v['MinorVersion']}, the project needs {wanted}")
            return place / "Engine"
    stop(f"Unreal {wanted} not found; set UE_ROOT")


def editor(person=False):
    folder = engine() / "Binaries" / SYSTEM
    names = ("UnrealEditor-Cmd", "UnrealEditor.app/Contents/MacOS/UnrealEditor", "UnrealEditor-Cmd.exe")
    if person:
        # A bare program never becomes the active app on a Mac, and the keys go to the Terminal. Only the app gets them.
        names = ("UnrealEditor.app/Contents/MacOS/UnrealEditor", "UnrealEditor.exe", *names)
    for name in names:
        if (folder / name).exists():
            return folder / name
    stop(f"no editor in {folder}")


def size(folder):
    """In bytes, as the disk counts them."""
    total = 0
    for place, _, files in os.walk(folder):
        for name in files:
            try:
                about = os.lstat(os.path.join(place, name))
                # Windows doesn't say how much it takes on the disk.
                total += about.st_blocks * 512 if hasattr(about, "st_blocks") else about.st_size
            except OSError:
                pass  # Gone in the meantime.
    return total


def space():
    """Only where FF_HOME is set: a computer that belongs to somebody."""
    if "FF_HOME" not in os.environ:
        return
    home = Path(os.environ["FF_HOME"]).resolve()
    if home != ROOT and home not in ROOT.parents:
        stop("FF_HOME must hold this checkout")
    # Pictures and logs of earlier runs are only ours and can go.
    for old in ("Saved/Screenshots", "Saved/Logs", "Saved/Crashes", "Saved/Autosaves"):
        shutil.rmtree(HERE / old, ignore_errors=True)
    used, free = size(home), shutil.disk_usage(home).free
    print(f"we take {used / 1e9:.1f} of {LIMIT_GB} GB; {free / 1e9:.0f} GB free on the disk")
    if used > LIMIT_GB * 1e9:
        stop("we take too much room")
    if free < FREE_GB * 1e9:
        stop("too little room left on the disk")


def other_editors(listed):
    """Editors that are not ours, in what `ps -Axo pid=,command=` prints."""
    return [line for line in listed.splitlines()
            if re.search(r"/UnrealEditor(-Cmd)?( |$)", line) and str(PROJECT) not in line]


def free_memory():
    """In percent, or None where nothing tells."""
    if SYSTEM != "Mac":
        return None
    said = subprocess.run(["memory_pressure", "-Q"], capture_output=True, text=True).stdout
    found = re.search(r"free percentage: (\d+)%", said)
    return int(found[1]) if found else None


def others():
    """Whether somebody else's editor is open. Always no on a computer that is ours."""
    if "FF_HOME" not in os.environ or SYSTEM == "Win64":
        return False
    return bool(other_editors(subprocess.run(["ps", "-Axo", "pid=,command="], capture_output=True, text=True).stdout))


def room():
    """Waits until there is enough memory for a heavy step beside what the owner is doing."""
    if "FF_HOME" not in os.environ:
        return
    # Two editors on one cache server: the second shuts down the first one's.
    if "\nbDesiredPortFromDataPath=True" not in (HERE / "Config/DefaultEngine.ini").read_text("utf-8"):
        stop("our cache server has no port of its own")
    until = time.monotonic() + WAIT_MINUTES * 60
    while (free := free_memory()) is not None and free < FREE_MEMORY:
        if time.monotonic() > until:
            stop(f"only {free}% of the memory is free")
        print(f"{free}% of the memory is free, waiting for {FREE_MEMORY}%", flush=True)
        time.sleep(30)


def cache():
    """Unreal's own cache goes in our folder too; its size limit is in Config/DefaultEngine.ini."""
    return [f"-ZenDataPath={Path(os.environ['FF_HOME']).resolve() / 'Cache'}"] if "FF_HOME" in os.environ else []


def models():
    run(sys.executable, HERE / "Make/prepare.py")


def expedition_land(core):
    """Keep the original Abbey and the valley's identically named pack separate."""
    folder = HERE / "Data/Made"
    folder.mkdir(parents=True, exist_ok=True)
    for script, *out in (("build_abbey.py", folder / "abbey.ffmap"),
                         ("build_extraction.py", folder / "expeditions", "--packs-only")):
        if subprocess.run([sys.executable, str(core / "world" / script), *map(str, out)]).returncode:
            print(f"make.py: world/{script} failed (it needs numpy and scipy): its expeditions can't be chosen")


def home_land(core):
    """The game's own land, for every game that begins in the main menu. Not in git. Made once, in four minutes; a new one
    is made only when the old file is deleted."""
    source = core / "client/world/maps/world.ffmap"
    # The models that stand in place of its boxes are listed beside it; a land from before them is made anew.
    if not source.exists() or not source.with_suffix(".ffmodels").exists():
        source.parent.mkdir(parents=True, exist_ok=True)
        if subprocess.run([sys.executable, str(core / "world/build_map.py"), str(source)]).returncode:
            print("make.py: no land of the game (world/build_map.py needs numpy and scipy): the menu plays on a small made-up one")
            return
    for file in (source, source.with_suffix(".ffblocks"), source.with_suffix(".ffmodels")):
        if file.exists():
            shutil.copyfile(file, HERE / "Data/Made" / file.name)


def library():
    """The game's library: crates/client-lib, with the menus in it."""
    core = Path(os.environ.get("FF_CORE", ROOT))
    expedition_land(core)
    home_land(core)
    file = {"Mac": "libff_game.dylib", "Win64": "ff_game.dll", "Linux": "libff_game.so"}[SYSTEM]
    target = HERE / "Library" / SYSTEM / file
    if not shutil.which("cargo"):
        if not target.exists():
            stop(f"no Rust here, and no ready library at {target}")
        print("no Rust here: the ready library is used")
        return
    run("cargo", "build", "--release", "-p", "ff-client-lib", cwd=core)
    target.parent.mkdir(parents=True, exist_ok=True)
    # A new file, not new contents: a library that is in use stays whole.
    fresh = target.with_suffix(".new")
    shutil.copyfile(Path(os.environ.get("CARGO_TARGET_DIR", core / "target")) / "release" / file, fresh)
    fresh.replace(target)


def compile_():
    batch = engine() / "Build/BatchFiles"
    script = batch / "Build.bat" if SYSTEM == "Win64" else batch / SYSTEM / "Build.sh"
    run(script, "FactoryFighterEditor", SYSTEM, "Development", f"-Project={PROJECT}", "-WaitMutex", "-NoHotReload",
        *(["-MaxParallelActions=4"] if others() else []))


# Every change to a mesh would build its distance field again, one or two seconds each time, and an import changes
# each mesh about twenty times. So the import does without, and they are built once, when first drawn.
NO_FIELDS = "-ini:Engine:[/Script/Engine.RendererSettings]:r.GenerateMeshDistanceFields=False"


def assets(**more):
    """Without a window: the editor would stand in the way of whoever works here, with a box that pops up for every file.
    On a computer that belongs to somebody there is no window at all, whatever happens. Elsewhere it is the last try."""
    result = HERE / "Saved/assets.txt"
    script = HERE / "Make/assets.py"
    tries = [["-RenderOffScreen", f"-ExecutePythonScript={script}"], ["-RenderOffScreen", "-run=pythonscript", f"-script={script}"]]
    if "FF_HOME" not in os.environ:
        tries.append([f"-ExecutePythonScript={script}"])
    if "factory" in ({**os.environ, **more}.get("FF_AREAS") or "factory").split(","):
        # Always made new, and it names every model: when one of them is gone the editor can't delete it any more.
        (HERE / "Content/Made/Factory/Models.uasset").unlink(missing_ok=True)
    for number, way in enumerate(tries, 1):
        result.unlink(missing_ok=True)
        subprocess.run([str(editor()), str(PROJECT), *cache(), *way, NO_FIELDS,
                        "-unattended", "-nosplash", "-nopause", "-stdout", "-FullStdOutLogOutput"], env={**os.environ, **more})
        if result.exists():
            break
        print(f"try {number} of {len(tries)}: the editor ended before the scripts did", flush=True)
    text = result.read_text("utf-8") if result.exists() else "failed: the editor ended before the scripts did"
    print(text)
    if "failed" in text:
        stop("assets")


def test():
    report = HERE / "Saved/Report"
    shutil.rmtree(report, ignore_errors=True)
    subprocess.run([str(editor()), str(PROJECT), *cache(), "-ExecCmds=Automation RunTests FactoryFighter;Quit", f"-ReportExportPath={report}",
                    "-unattended", "-nosplash", "-nopause", "-nullrhi", "-stdout"])
    # On a Mac the exit code says nothing; the report does.
    file = report / "index.json"
    if not file.exists():
        stop("the tests left no report")
    found = json.loads(file.read_text("utf-8-sig"))
    print(f"{found['succeeded']} good, {found['failed']} failed")
    if found["failed"] or not found["succeeded"]:
        stop("tests")


def package():
    """The game as one program that needs no editor. Each build goes into a folder of its own, FF_HOME/game/TIME-VERSION,
    so a game that is running stays whole; the shortcut on the desktop then points at the newest one."""
    home = Path(os.environ["FF_HOME"]).resolve() if "FF_HOME" in os.environ else HERE / "Saved"
    games = home / "game"
    version = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    new = games / "unfinished"
    shutil.rmtree(new, ignore_errors=True)
    batch = engine() / "Build/BatchFiles"
    # What players get. Only such a build keeps their worlds outside its own folder.
    config = "Shipping" if "--shipping" in sys.argv else "Development"
    run(batch / ("RunUAT.bat" if SYSTEM == "Win64" else "RunUAT.sh"), "BuildCookRun", f"-project={PROJECT}", "-noP4",
        f"-platform={SYSTEM}", f"-clientconfig={config}", "-build", "-cook", "-stage", "-pak", "-archive",
        f"-archivedirectory={new}", "-nocompileeditor", "-utf8output")
    built = games / f"{time.strftime('%Y%m%d-%H%M%S')}-{version}"
    new.rename(built)
    # The one before stays. Windows refuses to rename a folder with a running game in it: that one stays for next time.
    for old in sorted(f for f in games.iterdir() if f.is_dir())[:-2]:
        try:
            gone = old.rename(old.with_name(old.name + ".old"))
        except OSError:
            continue
        shutil.rmtree(gone, ignore_errors=True)
    if SYSTEM == "Win64":
        program = next(built.glob("*/FactoryFighter.exe"), None) or stop(f"no FactoryFighter.exe in {built}")
        shortcut(program, home / "player")


def shortcut(program, player):
    """The one icon on the desktop. Worlds, settings and reports stay in `player`, outside every build."""
    kept = player / "GameUserSettings.ini"
    if not kept.exists():
        player.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(HERE / "Config/DefaultGameUserSettings.ini", kept)
    words = f'"-UserDir={player}" "-FFWorlds={player / "worlds"}" "-GameUserSettingsINI={kept}"'
    script = ("$link = (New-Object -ComObject WScript.Shell).CreateShortcut("
              "[Environment]::GetFolderPath('Desktop') + '\\Factory fighter.lnk'); "
              "$link.TargetPath = $env:FF_LINK_PROGRAM; $link.Arguments = $env:FF_LINK_WORDS; $link.Save()")
    run("powershell", "-NoProfile", "-Command", script, env={**os.environ, "FF_LINK_PROGRAM": str(program), "FF_LINK_WORDS": words})


def settings():
    """The levels of our own file, fresh for every run. The game keeps its settings when it ends, so a run at the
    best level would otherwise change every later one, and what the player has set would change our pictures."""
    file = HERE / "Saved/Runs/GameUserSettings.ini"
    file.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(HERE / "Config/DefaultGameUserSettings.ini", file)
    return f"-GameUserSettingsINI={file}"


def game(*more, wide=1920, high=1080, level="/Game/Made/Maps/Yard", person=False):
    # A packaged game knows its own project, and spends less time beside the graphics chip than the editor does. Without
    # FFPlay it would open its menu, where nobody stands in the world yet.
    packaged = next((w[7:] for w in sys.argv[1:] if w.startswith("--game=")), None)
    # A Mac keeps the log outside the project unless told where.
    run(*([packaged] if packaged else [editor(person), PROJECT]), level, *(["-FFPlay"] if packaged else []), *cache(), f"-abslog={HERE / 'Saved/Logs/FactoryFighter.log'}", "-game", "-windowed", f"-ResX={wide}", f"-ResY={high}", "-nosplash", *more)


def said(option):
    for word in sys.argv[1:]:
        if word.startswith(f"--{option}="):
            return Path(word.split("=", 1)[1]).resolve()
    stop(f"which folder? --{option}=FOLDER")


def out():
    folder = said("out")
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def film(script, *more, real=False):
    folder = out()
    frames = HERE / "Saved/Screenshots"
    shutil.rmtree(frames, ignore_errors=True)
    # Counts frames, not time: 30 for every second, however long each takes.
    # With `real` the clock goes on as always, and the pictures come as fast as they are drawn.
    clock = [] if real else ["-benchmark", "-fps=30"]
    if "--screens" in sys.argv:
        # A film leaves out the menus and the bar. These few pictures show what the player sees.
        game("-RenderOffScreen", settings(), *more, *clock, "-unattended", f"-FFPictures={folder}")
        return
    game("-RenderOffScreen", settings(), *more, *clock, "-dumpmovie", "-unattended")
    found = sorted(frames.rglob("MovieFrame*"), key=lambda f: int(re.search(r"(\d+)\.\w+$", f.name)[1]))
    if not found:
        stop("no pictures came out")
    # Before the walk begins it stands still until everything is loaded.
    found = found[-int(30 * json.loads(script.read_text("utf-8"))["seconds"]):]
    for i, frame in enumerate(found):
        frame.replace(folder / f"{i:05d}{frame.suffix}")
    print(f"{len(found)} pictures in {folder}")


def walk():
    film(HERE / "Data/walk.json", "-FFWalk")


def sky():
    """--weather=hour=0,rain=1 for night or rain (-FFWeather, see Source/FFLink/Public/FFLinkSubsystem.h)."""
    return [f"-FFWeather={w[10:]}" for w in sys.argv[1:] if w.startswith("--weather=")]


def screen():
    """--size=2560x1440, or as large as always. ForceRes, or a screen smaller than that would cut the picture down."""
    size = next((w[7:] for w in sys.argv[1:] if w.startswith("--size=")), None)
    if not size:
        return {}, []
    wide, _, high = size.partition("x")
    if not (wide.isdigit() and high.isdigit()):
        stop("--size=WIDExHIGH")
    return {"wide": int(wide), "high": int(high)}, ["-ForceRes"]


def act():
    """The player walks and builds by itself. --script=FILE instead of Data/act.json, --map=FILE for real land,
    and --weather."""
    given = {w.split("=", 1)[0] for w in sys.argv[1:]}
    script = said("script") if "--script" in given else HERE / "Data/act.json"
    about = json.loads(script.read_text("utf-8"))
    # Here the game has no server, so a weapon is refused and nobody else is there. A script that fights is for `play`.
    if any(deed.get("weapon") or deed.get("blow") for deed in about.get("do", [])):
        print("make.py: the script fights, which needs a world with a server: filming it with `play`")
        return play()
    prepared = [f"-FFPrepare={script}"] if "yard" in about else []
    # With `watch`, nobody plays: the eyes circle a place, see FFWatch.h.
    plays = [f"-FFWatch={script}", f"-FFWatchFor={about['seconds']}"] if "watch" in about else [f"-FFAct={script}"]
    film(script, *plays, *prepared, *([f"-FFMap={said('map')}"] if "--map" in given else []), *sky(), *about.get("with", []))


def duel():
    """The recorded sword fight, from beginning to end."""
    film(HERE / "Data/duel.json", "-FFDuel", "-FFBare")


def pictures():
    game("-RenderOffScreen", settings(), "-FFWalk", "-benchmark", "-fps=30", "-unattended", f"-FFPictures={out()}")


def style_of(branch):
    """The assets/style of another branch of our repository, to try it out."""
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9/_-]*", branch):
        stop(f"{branch!r} is no branch")
    folder = HERE / "Data/Made/style_try"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    run("git", "fetch", "-q", "--depth=1", "origin", branch, cwd=ROOT)
    pack = folder / "style.tar"
    run("git", "archive", f"--output={pack}", "FETCH_HEAD", "assets/style", cwd=ROOT)
    run("tar", "-xf", pack, "-C", folder)
    return folder / "assets/style"


def staged(job):
    """Brings the models of one job in, and gives the folder with its views and light."""
    sys.path.insert(0, str(HERE / "Make"))
    import stage
    prepared = HERE / "Data/Made/stage"
    asked = stage.prepare(job, prepared, HERE / "Data/light.json")
    more = {"FF_AREAS": "sky,look"}
    if asked.get("style"):
        more = {"FF_AREAS": "style,sky,look", "FF_STYLE": str(style_of(asked["style"]))}
    assets(**more)
    return prepared


def look(job=None, target=None):
    """A few minutes: brings the models in, and takes a picture from every view."""
    from PIL import Image
    target = target or out()
    prepared = staged(job or said("job"))
    shots = HERE / "Saved/Look"
    shutil.rmtree(shots, ignore_errors=True)
    shots.mkdir(parents=True)
    room()
    # Here the picture counts, not the speed: the best levels, and every picture on a surface loaded whole.
    # Without a window: exactly this size on every screen, and nobody is disturbed.
    game("-RenderOffScreen", settings(), "-benchmark", "-fps=30", "-unattended", f"-FFStage={shots}", f"-FFLight={prepared / 'light.json'}",
         f"-dpcvars={','.join(BEST)}")
    if not (shots / "times.txt").exists():
        stop("the game ended before the last picture")
    for shot in sorted(shots.glob("*.png")):
        Image.open(shot).convert("RGB").save(target / f"{shot.stem}.jpg", quality=92)
    shutil.copyfile(shots / "times.txt", target / "times.txt")


def land():
    """Pictures of the piece by the brook, from the views in its stage.json. Its assets must be there."""
    from PIL import Image
    level = next((w[8:] for w in sys.argv[1:] if w.startswith("--level=")), "/Game/Made/Brook/L_Brook")
    tried = [] if "--fast" in sys.argv else list(BEST)
    tried += [one for w in sys.argv[1:] if w.startswith("--set=") for one in w[6:].split(",")]
    target, stage = out(), HERE / "Data/Made/stage"
    stage.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(HERE / "Data/Made/brook/stage.json", stage / "stage.json")
    shots = HERE / "Saved/Look"
    shutil.rmtree(shots, ignore_errors=True)
    shots.mkdir(parents=True)
    room()
    game("-RenderOffScreen", settings(), "-benchmark", "-fps=30", "-unattended", f"-FFStage={shots}",
         f"-FFLight={HERE / 'Data/Made/brook/light.json'}", *([f"-dpcvars={','.join(tried)}"] if tried else []), level=level)
    if not (shots / "times.txt").exists():
        stop("the game ended before the last picture")
    for shot in sorted(shots.glob("*.png")):
        Image.open(shot).convert("RGB").save(target / f"{shot.stem}.jpg", quality=92)
    shutil.copyfile(shots / "times.txt", target / "times.txt")


def condition():
    """What makes a Mac slower: its battery, its saving of power and its heat."""
    if SYSTEM != "Mac":
        return "unknown"
    said = [subprocess.run(["pmset", "-g", *which], capture_output=True, text=True).stdout for which in (["batt"], [], ["therm"])]
    source = re.search(r"drawing from '([^']+)'", said[0])
    lines = [line.strip() for line in said[1].splitlines() if "lowpowermode" in line] + [line.strip() for line in said[2].splitlines() if line.strip()]
    return "; ".join([source[1] if source else "unknown power", *lines])


def costs():
    sys.path.insert(0, str(HERE / "Make"))
    import costs as part
    from PIL import Image
    target = out()
    name = next((w[8:] for w in sys.argv[1:] if w.startswith("--place=")), None) or stop("which place? --place=NAME")
    about = json.loads((HERE / "Data/costs.json").read_text("utf-8"))
    quality = json.loads((HERE / "Data/quality.json").read_text("utf-8")) if "--levels" in sys.argv else None
    compare = quality or "--compare" in sys.argv or "--steps" in sys.argv
    if "--steps" in sys.argv:
        about = part.steps(about, json.loads((HERE / "Data/quality.json").read_text("utf-8")), name)
    about = part.levels(about, quality) if quality else about
    where = about["places"][name]
    if where.get("job"):
        staged(said("job"))
    only = next((w[8:].split(",") for w in sys.argv[1:] if w.startswith("--views=")), ())
    plan = part.plan(about, name, HERE / "Data/Made", compare, only)
    shots = HERE / "Saved/Costs"
    shutil.rmtree(shots, ignore_errors=True)
    shots.mkdir(parents=True)
    (shots / "plan.json").write_text(json.dumps(plan), "utf-8")
    more = ["-FFBare"] if where.get("bare") else []
    if where.get("job"):
        more.append(f"-FFStage={shots}")
    if "sample" in where:
        more.append(f"-FFFactorySample={where['sample']}")
    if "map" in where:
        more.append(f"-FFMap={ROOT / where['map']}")
    if "prepare" in where:
        more.append(f"-FFPrepare={HERE / 'Data' / where['prepare']}")
    if "light" in where:
        more.append(f"-FFLight={HERE / 'Data/Made' / where['light']}")
    size, force = screen()
    more += [*sky(), *force]
    before = condition()
    # The log of an earlier run would be taken for this one's.
    log = HERE / "Saved/Logs/FactoryFighter.log"
    log.unlink(missing_ok=True)
    # With the game's own settings, and as fast as it can. The window with the parts of a picture stays shut: it would be drawn
    # in every picture after it and cost 0.7 ms on the graphics chip and 2 on the processor.
    game("-RenderOffScreen", settings(), "-benchmark", "-fps=30", "-unattended", f"-FFCosts={shots / 'plan.json'}", f"-FFCostsOut={shots}", *more,
         "-ExecCmds=r.VSync 0,t.MaxFPS 0,r.ProfileGPU.ShowUI 0", level=where.get("level", "/Game/Made/Maps/Yard"), **size)
    if not (shots / "costs.csv").exists():
        stop("nothing was measured")
    for shot, called in part.pictures(plan, shots).items():
        Image.open(shot).convert("RGB").save(target / f"{called}.jpg", quality=88)
    rows = part.read(shots / "costs.csv")
    text = (part.compared if compare else part.table)(rows) + (part.reached(rows, quality) if quality else "")
    drew = shots / "settings.txt"
    card = [line for line in drew.read_text("utf-8-sig").splitlines() if line.startswith(("card", "size"))] if drew.exists() else []
    text += f"\n{'; '.join(card)}\nbefore: {before}\nafter: {condition()}\n"
    (target / "costs.txt").write_text(text, "utf-8")
    if log.exists():
        (target / "parts.txt").write_text(part.parts(log.read_text("utf-8-sig", "replace")), "utf-8")
    print(text)
    for file in ("costs.csv", "settings.txt"):
        if (shots / file).exists():
            shutil.copyfile(shots / file, target / file)
    if not (shots / "settings.txt").exists():
        stop("the game ended before the last trial; costs.txt holds what it got to")


def route():
    """How long every picture takes while a player walks, turns, opens the bag and builds (Data/routes.json), not only the
    middle one as `costs`. --only=NAME,NAME for some of the ways, --levels=high,middle, --runs=2: the first run of a version
    is a cold one. --size and --game as for `costs`. --screens takes pictures on the way instead, to see what was measured."""
    sys.path.insert(0, str(HERE / "Make"))
    import route as part
    target = out()
    given = dict(w[2:].split("=", 1) for w in sys.argv[1:] if w.startswith("--") and "=" in w)
    names = [level["name"] for level in json.loads((HERE / "Data/quality.json").read_text("utf-8"))["levels"]]
    levels = given.get("levels", "high").split(",")
    if unknown := [level for level in levels if level not in names]:
        stop(f"there is no level {unknown[0]}, only {' '.join(names)}")
    ways = part.scripts(json.loads((HERE / "Data/routes.json").read_text("utf-8")))
    only = given["only"].split(",") if "only" in given else list(ways)
    if unknown := [name for name in only if name not in ways]:
        stop(f"there is no way {unknown[0]}, only {' '.join(ways)}")
    size, force = screen()
    log = HERE / "Saved/Logs/FactoryFighter.log"
    found, card, before = [], "", condition()
    for level in levels:
        for run_ in range(1, int(given.get("runs", 1)) + 1):
            for name in only:
                script = target / f"{name}.json"
                script.write_text(json.dumps(ways[name]), "utf-8")
                frames = target / f"{name}-{level}-{run_}.csv"
                kept = settings()
                with open(HERE / "Saved/Runs/GameUserSettings.ini", "a", encoding="utf-8") as file:
                    file.write(part.bar(ways[name]["bar"]))
                shots = target / f"{name}-{level}"
                shots.mkdir(exist_ok=True)
                seen = [f"-FFPictures={shots}"] if "--screens" in sys.argv else [f"-FFFrames={frames}"]
                log.unlink(missing_ok=True)
                # Nothing is drawn beforehand, nothing eased: the level as it is, as fast as it goes, by the real clock.
                game("-RenderOffScreen", kept, f"-FFAct={script}", f"-FFPrepare={script}", *the_land(), *sky(), *force, "-unattended", *seen,
                     f"-ExecCmds=ff.Adapt 0,ff.Quality {names.index(level)},r.VSync 0,t.MaxFPS 0", **size)
                if "--screens" in sys.argv:
                    continue
                shots.rmdir()
                if not frames.exists():
                    stop(f"{name}: no picture was measured")
                pictures, card = part.read(frames.read_text("utf-8"), log.read_text("utf-8-sig", "replace"))
                found += part.rows(name, level, run_, ways[name], pictures)
                # After every way, so that a crash leaves what was measured before it.
                (target / "route.md").write_text(f"{part.table(found)}\n{card}, {size.get('wide', 1920)}x{size.get('high', 1080)}, "
                                                 f"{'packaged' if 'game' in given else 'editor'} game. Before: {before}. Times in ms.\n", "utf-8")
                (target / "route.tsv").write_text(part.sheet(found), "utf-8")
    if found:
        print((target / "route.md").read_text("utf-8"))


def looks():
    """One job after the other. A job is ready when it holds a file called `ready`, which is copied last."""
    if "FF_HOME" not in os.environ:
        stop("needs FF_HOME")
    base = Path(os.environ["FF_HOME"]).resolve() / "looks"
    inside, outside = base / "in", base / "out"
    inside.mkdir(parents=True, exist_ok=True)
    outside.mkdir(exist_ok=True)
    print(f"waiting for jobs in {inside}", flush=True)
    last = time.monotonic()
    # Doesn't stay around for ever on somebody's computer.
    while time.monotonic() - last < 3 * 3600 and not (base / "stop").exists():
        ready = sorted(inside.glob("*/ready"), key=lambda f: f.stat().st_mtime)
        if not ready:
            time.sleep(5)
            continue
        job = ready[0].parent
        target = outside / job.name
        shutil.rmtree(target, ignore_errors=True)
        target.mkdir()
        start = time.monotonic()
        # In a process of its own, so that one bad job doesn't end the waiting.
        with open(target / "log.txt", "wb") as log:
            code = subprocess.run([sys.executable, str(HERE / "make.py"), "look", f"--job={job}", f"--out={target}"],
                                  stdout=log, stderr=subprocess.STDOUT).returncode
        shutil.rmtree(job)
        (target / "done").write_text(f"{'failed' if code else 'good'} after {time.monotonic() - start:.0f} s\n", "utf-8")
        print(f"{job.name}: {(target / 'done').read_text('utf-8').strip()}", flush=True)
        for old in sorted(outside.iterdir(), key=lambda f: f.stat().st_mtime)[:-20]:
            shutil.rmtree(old)
        last = time.monotonic()
    (base / "stop").unlink(missing_ok=True)


def the_land():
    """The big map, once it is made (client/world/maps). Without it the game has a small made-up land."""
    land = ROOT / "client/world/maps/world.ffmap"
    if not land.exists():
        print("no big map here (world/build_map.py makes it): a small land instead")
    return [f"-FFMap={land}"] if land.exists() else []


def fine():
    """How many real pixels the main screen of a Mac has for one point: 2 on Retina, elsewhere 1."""
    if sys.platform != "darwin":
        return 1
    import ctypes
    screens = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
    screens.CGDisplayCopyDisplayMode.restype = ctypes.c_void_p
    for ask in (screens.CGDisplayModeGetWidth, screens.CGDisplayModeGetPixelWidth):
        ask.argtypes, ask.restype = [ctypes.c_void_p], ctypes.c_size_t
    mode = screens.CGDisplayCopyDisplayMode(screens.CGMainDisplayID())
    return max(1, round(screens.CGDisplayModeGetPixelWidth(mode) / screens.CGDisplayModeGetWidth(mode))) if mode else 1


def play():
    """Nothing is built and nothing is waited for: whoever wants to play sits in front of it."""
    if any(w.startswith("--script=") for w in sys.argv[1:]):
        script = said("script")
        worlds = HERE / "Saved/Runs/Worlds"
        shutil.rmtree(worlds, ignore_errors=True)
        # The server's time is the real one, so here the game's is too.
        film(script, "-FFMenu", "-FFFirst", f"-FFWorlds={worlds}", f"-FFAct={script}", *the_land(), real=True)
        return
    # On a computer that belongs to somebody the next version comes in another folder, so what is theirs stays outside.
    player = Path(os.environ["FF_HOME"]).resolve() / "player" if "FF_HOME" in os.environ else HERE / "Saved/Player"
    kept = player / "GameUserSettings.ini"
    if not kept.exists():
        kept.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(HERE / "Config/DefaultGameUserSettings.ini", kept)
    # The size is in real pixels. Without ForceRes the engine cuts it down to the largest mode a Mac names, which is too small.
    times = fine()
    game("-FFMenu", f"-FFWorlds={player / 'worlds'}", f"-GameUserSettingsINI={kept}", *the_land(), "-ForceRes", wide=1600 * times, high=900 * times, person=True)


def menu():
    """The main menu with its factory behind it. --map=FILE for real land, --out=FOLDER films it."""
    given = {w.split("=", 1)[0] for w in sys.argv[1:]}
    land = [f"-FFMap={said('map')}"] if "--map" in given else []
    if "--out" not in given:
        game(settings(), "-FFMenu", *land, person=True)
        return
    script = HERE / "Data/menu.json"
    film(script, "-FFMenu", f"-FFWatchFor={json.loads(script.read_text('utf-8'))['seconds']}", *land)


def open_editor():
    run(editor(), PROJECT, *cache())


STEPS = {"models": models, "library": library, "compile": compile_, "assets": assets, "test": test,
         "space": space, "walk": walk, "act": act, "duel": duel, "pictures": pictures, "play": play, "menu": menu, "look": look, "land": land, "costs": costs, "route": route, "looks": looks, "editor": open_editor, "package": package}

if __name__ == "__main__":
    chosen = [a for a in sys.argv[1:] if not a.startswith("--")] or FIRST
    unknown = [a for a in chosen if a not in STEPS]
    if unknown:
        stop(f"unknown: {' '.join(unknown)}; there are {' '.join(STEPS)}")
    for step in chosen:
        if step not in ("space", "models", "looks", "play"):
            space()
        if step not in ("space", "models", "library", "looks", "play"):
            room()
        start = time.monotonic()
        STEPS[step]()
        print(f"{step}: {time.monotonic() - start:.0f} s", flush=True)

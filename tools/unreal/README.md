# Unreal, built by a computer on its own

- `station.py` brings one version to life: compile, levels, tests, the fixed walk.
- `watch.py` does that day and night, with films and measurements. Its first lines say how to order something.
- `art.py` brings the models from the branch `art`, only the packs that changed.
- `windows/setup.ps1` sets a Windows computer up for it, `windows/start.cmd` runs it.
- `windows/play.cmd` (with `play.py`) ends the round and starts the game that was last built.
- The round also packages the game (`make.py package`): the desktop icon "Factory fighter" starts the newest one.

## Setting up a Windows computer

It needs Windows 11 (or 10, 22H2), a graphics card that Unreal knows, and about 260 GB free. In PowerShell:

    irm https://raw.githubusercontent.com/nicklasdiener009-debug/bbachjumper/main/tools/unreal/windows/setup.ps1 -OutFile "$env:TEMP\setup.ps1"
    powershell -ExecutionPolicy Bypass -File "$env:TEMP\setup.ps1"

It says what it will install and asks before it begins. Only signing in at Epic and installing Unreal in Epic's
launcher is left to a person; the first build begins by itself after that, and takes hours.

Everything of ours is in one folder: `results/` holds what came out, `status.json` what happens now, `orders/` what
somebody asked for. Closing the window, or a file called `stop`, ends it at once.

**State: tried with Windows' Python and git under Wine, with small programs in place of Unreal. Not yet on a real Windows.**

#!/usr/bin/env python3
"""Cuts the recorded calls of crates/sound/data/recordings/ out of free recordings.

    python3 crates/sound/source/recordings.py FOLDER

FOLDER holds the files of the sources below, unpacked, by the paths given here. Writes one wave
file per take (one channel, 24 kHz), the list in crates/sound/src/recordings.rs, and the entries in
assets/assets.json. Needs numpy, scipy and ffmpeg.
"""
import hashlib
import json
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np
from scipy.signal import butter, resample_poly, sosfiltfilt

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "crates/sound/data/recordings"
RATE = 24000
OGA = "https://opengameart.org/content/"

# key: page, author, licence, file in FOLDER
SOURCES = {
    "sheep": (OGA + "sheep-baa", "mikewest, AntumDeluge", "CC0-1.0", "sheep-baa/sheep_baa.flac"),
    "caw": (OGA + "crow-caw", "zeroisnotnull", "CC0-1.0", "crow-caw/crow_caw.wav"),
    "crows": (OGA + "crows-singing", "IgnasD", "CC0-1.0", "crows-singing/Crows.ogg"),
    "growl": (OGA + "dog-growl", "bonebrah", "CC0-1.0", "dog-growl/dog-growl.ogg"),
    "snarl": (OGA + "dog-snarl-grunt-grumble", "qubodup", "CC0-1.0", "dog-snarl-grunt-grumble/dog_0_x/dog/dog-snarl.flac"),
    "growl2": (OGA + "dog-snarl-grunt-grumble", "qubodup", "CC0-1.0", "dog-snarl-grunt-grumble/dog_0_x/dog/dog-growl.flac"),
    "grumble": (OGA + "dog-snarl-grunt-grumble", "qubodup", "CC0-1.0", "dog-snarl-grunt-grumble/dog_0_x/dog/dog-grumble.flac"),
    "grunt": (OGA + "dog-grunt", "qubodup", "CC0-1.0", "dog-grunt/dog-frieda-grunt-96khz-01.flac"),
    **{f"bark{n}": (OGA + "dog-sounds", "pauliuw", "CC0-1.0", f"dog-sounds/dog_x/Dog/Dog Bark{'' if n == 0 else f' {n}'}.wav") for n in range(4)},
    "dog1": (OGA + "dog-sounds", "pauliuw", "CC0-1.0", "dog-sounds/dog_x/Dog/Dog 1.wav"),
    "sad": (OGA + "dog-sounds", "pauliuw", "CC0-1.0", "dog-sounds/dog_x/Dog/Sad Dog.wav"),
    **{f"forest{n}": (OGA + "forest-bird-sounds", "pauliuw", "CC0-1.0", f"forest-bird-sounds/forest_birds_x/Forest Birds/Forest Birds {n}.wav") for n in range(1, 11)},
    "howls": ("https://commons.wikimedia.org/wiki/File:Wolf_howls.ogg", "US Fish and Wildlife Service",
              "public domain (US government work)", "Wolf_howls.ogg"),
    "garden": (OGA + "ambient-bird-sounds", "isaiah658", "CC0-1.0", "ambient-bird-sounds/birds-isaiah658_0.ogg"),
}

# sound: (high pass in Hz, takes of (source, from, to, speed)); `to` 0 is the end
DOG, BIRD = 120, 1500
CUTS = {
    "bird": (BIRD, [("forest4", 0.17, 1.92, 1), ("forest4", 3.6, 4.95, 1), ("forest2", 0.05, 2.09, 1), ("forest2", 2.2, 3.61, 1),
                    ("forest1", 0, 0, 1), ("forest5", 1.6, 3.37, 1), ("forest3", 0, 0, 1), ("forest6", 0, 0, 1)]),
    "thrush": (BIRD, [("garden", 3.21, 4.86, 1), ("garden", 5.77, 7.6, 1), ("garden", 14.9, 16.75, 1), ("garden", 11.44, 12.34, 1)]),
    "finch": (BIRD, [("forest7", 1.34, 2.39, 1), ("forest8", 0, 0, 1), ("forest10", 0, 0, 1), ("forest9", 0, 0, 1)]),
    "lark": (BIRD, [("garden", 8.35, 9.56, 1), ("garden", 19.16, 20.33, 1), ("garden", 12.51, 13.79, 1)]),
    "raven": (350, [("caw", 0, 0, 0.82), ("crows", 1.69, 2.69, 0.85), ("crows", 3.1, 4.06, 0.85), ("crows", 0, 1.33, 0.85)]),
    "hound_bark": (DOG, [(f"bark{n}", 0, 0, 1) for n in range(4)]),
    "alarm_dogs": (DOG, [("dog1", 0, 3.2, 1), ("dog1", 2.7, 0, 1)]),
    "hound_snarl": (DOG, [("snarl", 0, 0, 1), ("growl", 0, 0, 1), ("growl2", 0, 0, 1)]),
    "hound_yelp": (DOG, [("sad", 0.13, 0.42, 1), ("sad", 3.2, 3.75, 1), ("sad", 0.13, 0.42, 1.12)]),
    "dog_huff": (DOG, [("grunt", 0, 0, 1), ("grumble", 0, 0, 1)]),
    "wolf_growl": (60, [("growl", 0, 0, 0.74), ("growl2", 0, 0, 0.72), ("grumble", 0, 0, 0.76)]),
    "wolf_snarl": (90, [("snarl", 0, 0, 0.84), ("growl", 0, 0, 0.9)]),
    "wolf": (150, [("howls", 3.35, 8.4, 1), ("howls", 8.5, 13.1, 1), ("howls", 20.4, 26.0, 1)]),
    "ewe_bleat": (200, [("sheep", 0, 0, 0.9), ("sheep", 0, 0, 0.96), ("sheep", 0, 0, 1.03)]),
    "lamb_bleat": (300, [("sheep", 0, 0, 1.3), ("sheep", 0, 0, 1.38), ("sheep", 0, 0, 1.45)]),
}


def cut(folder, high, key, start, end, speed):
    args = ["ffmpeg", "-loglevel", "error", "-ss", str(start)] + (["-to", str(end)] if end else [])
    args += ["-i", str(folder / SOURCES[key][3]), "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"]
    x = np.frombuffer(subprocess.check_output(args), np.float32)
    x = sosfiltfilt(butter(4, high, "highpass", fs=RATE, output="sos"), x)
    if speed != 1:
        x = resample_poly(x, 100, round(100 * speed))
    x = x / np.abs(x).max() * 0.9
    ends = min(len(x) // 4, RATE // 50)
    x[:ends] *= np.linspace(0, 1, ends)
    x[-ends:] *= np.linspace(1, 0, ends)
    return np.round(x * 32767).astype("<i2")


def main(folder):
    OUT.mkdir(parents=True, exist_ok=True)
    listing = json.loads((ROOT / "assets/assets.json").read_text("utf-8"))
    listing["files"] = [e for e in listing["files"] if not e["path"].startswith("crates/sound/data/recordings/")]
    rows, longest = [], {}
    for name, (high, takes) in CUTS.items():
        files = []
        for n, (key, start, end, speed) in enumerate(takes, 1):
            x = cut(folder, high, key, start, end, speed)
            path = OUT / f"{name}_{n}.wav"
            with wave.open(str(path), "wb") as w:
                w.setnchannels(1)
                w.setsampwidth(2)
                w.setframerate(RATE)
                w.writeframes(x.tobytes())
            data = path.read_bytes()
            page, author, licence, _ = SOURCES[key]
            listing["files"].append({"path": path.relative_to(ROOT).as_posix(), "sha256": hashlib.sha256(data).hexdigest(),
                                     "size": len(data), "pack": "repository", "source": page, "author": author, "licence": licence,
                                     "changes": "cut, one channel, 24 kHz, high pass, level, speed; crates/sound/source/recordings.py"})
            files.append(path.name)
            longest[name] = max(longest.get(name, 0), len(x) / RATE)
        rows.append((name, files))
    (ROOT / "assets/assets.json").write_text(json.dumps(listing, indent=1, ensure_ascii=False) + "\n", "utf-8")
    lines = ["//! Written by `source/recordings.py`: do not edit.", "", "/// The recorded takes of each sound that has them.", "#[rustfmt::skip]",
             "pub(crate) const RECORDINGS: &[(&str, &[&[u8]])] = &["]
    for name, files in rows:
        lines.append(f'    ("{name}", &[')
        lines += [f'        include_bytes!("../data/recordings/{f}"),' for f in files]
        lines.append("    ]),")
    (ROOT / "crates/sound/src/recordings.rs").write_text("\n".join(lines + ["];", ""]), "utf-8")
    print({k: round(v, 2) for k, v in longest.items()})


if __name__ == "__main__":
    main(Path(sys.argv[1]))

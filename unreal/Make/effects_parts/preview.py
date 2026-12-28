"""Shows the effects without Unreal: python3 preview.py OUT [--film] [scene ...]

Our shader code runs in a browser, on a plain scene with the light of a time of day. It shows shapes, movement and
colours. How Unreal blends and brightens them is a little different, so pictures from the game decide.
Needs node with Playwright, and ffmpeg for a film.
"""
import json
import subprocess
import sys
from pathlib import Path

import looks
import codes

HERE = Path(__file__).resolve().parent
PICTURES = HERE.parents[2] / "assets/effects"
# The words that differ. Both have the same functions otherwise.
WORDS = {"float2": "vec2", "float3": "vec3", "float4": "vec4", "lerp": "mix", "frac": "fract", "fmod": "mod", "atan2": "atan"}
# Name: sun's height and direction, its light, the light of the sky, both as they arrive.
SCENES = {
    "day": {"sun": [42, 200], "light": [18.0, 16.0, 13.0], "sky": [5.0, 5.8, 7.0], "wind": [90, 40]},
    "late": {"sun": [18, 300], "light": [16.0, 11.5, 7.2], "sky": [3.2, 3.5, 4.4], "wind": [160, -30]},
    "against": {"sun": [14, 5], "light": [15.0, 10.0, 6.0], "sky": [3.0, 3.2, 4.0], "wind": [60, 20]},
    "night": {"sun": [35, 200], "light": [0.22, 0.27, 0.38], "sky": [0.10, 0.13, 0.20], "wind": [60, 20]},
    # Close by: from, to, how wide.
    "forge": {"sun": [18, 300], "light": [8.0, 5.8, 3.6], "sky": [1.6, 1.8, 2.2], "wind": [10, 0], "near": [[-260, 60, 170], [0, 20, 100], 60]},
    "chimney": {"sun": [30, 250], "light": [18.0, 15.0, 11.5], "sky": [4.0, 4.6, 5.8], "wind": [70, 60], "near": [[-300, -200, 500], [520, 0, 880], 58]},
    "rain": {"sun": [30, 250], "light": [1.2, 1.2, 1.2], "sky": [3.0, 3.3, 3.8], "wind": [60, 170], "rain": 0.8,
             "near": [[-520, -60, 170], [0, -250, 160], 75]},
    "snow": {"sun": [22, 250], "light": [2.0, 1.9, 1.8], "sky": [1.9, 2.2, 2.8], "wind": [40, 90], "rain": 0.8, "snow": 1.0,
             "near": [[-520, -60, 170], [0, -250, 160], 75]},
    "autumn": {"sun": [12, 330], "light": [13.0, 8.6, 5.0], "sky": [2.6, 2.8, 3.6], "wind": [30, 120], "leaves": 0.9, "turned": 1.0,
               "near": [[-520, 60, 170], [300, -60, 190], 70]},
    # Burst flasks: fire, smoke and tar in front, frost, powder and the decoy behind.
    "flasks": {"sun": [30, 250], "light": [18.0, 15.0, 11.5], "sky": [4.0, 4.6, 5.8], "wind": [40, 30], "born": 100.6,
               "near": [[-1750, 3000, 750], [250, 3000, 40], 62]},
    "flasks-night": {"sun": [35, 200], "light": [0.22, 0.27, 0.38], "sky": [0.10, 0.13, 0.20], "wind": [40, 30], "born": 100.6,
                     "near": [[-1750, 3000, 750], [250, 3000, 40], 62]},
    "water": {"sun": [30, 250], "light": [18.0, 15.0, 11.5], "sky": [4.0, 4.6, 5.8], "wind": [30, 20], "rings": True,
              "near": [[-420, -4180, 210], [260, -4020, 0], 62]},
}


def shader():
    words = "".join(f"#define {a} {b}\n" for a, b in WORDS.items()) + "#define saturate(x) clamp(x, 0.0, 1.0)\n"
    return words + "\n".join(codes.function(name) for name in codes.NODES)


def page():
    text = (HERE / "preview.html").read_text("utf-8")
    kinds = {"puffs": looks.PUFFS, "flames": looks.FLAMES, "sparks": looks.SPARKS, "clouds": looks.CLOUDS, "blazes": looks.BLAZES, "air": looks.AIR, "water": looks.WATER}
    lives = {name: looks.lives(p["seconds"]) for name, p in {**looks.PUFFS, **looks.CLOUDS}.items()}
    return text.replace("/*CODE*/", json.dumps(shader())).replace("/*LOOKS*/", json.dumps({**kinds, "lives": lives})) \
        .replace("/*SCENES*/", json.dumps(SCENES))


def main():
    words = [w for w in sys.argv[1:] if not w.startswith("--")]
    out = Path(words[0]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    (out / "page.html").write_text(page(), "utf-8")
    for name in ("smoke.png", "fire.png"):
        (out / name).write_bytes((PICTURES / name).read_bytes())
    subprocess.run(["node", str(HERE / "preview.js"), str(out), "film" if "--film" in sys.argv else "still",
                    *(words[1:] or SCENES)], check=True)
    if "--film" in sys.argv:
        for name in words[1:] or SCENES:
            subprocess.run(["ffmpeg", "-y", "-v", "error", "-framerate", "24", "-i", str(out / f"{name}-%03d.jpg"), "-c:v",
                            "libx264", "-pix_fmt", "yuv420p", "-crf", "18", str(out / f"{name}.mp4")], check=True)


if __name__ == "__main__":
    main()

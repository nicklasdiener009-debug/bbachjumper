"""Shows our light without Unreal: python3 look_preview.py OUT [picture ...]

Draws the sky of sky.py at every hour of Data/light.json in a browser, with a simple stand-in for Unreal's air, and
puts the grade of these hours and the palette on it. Pictures of the game named behind OUT get the palette and the
grades too, so that they show what a change does to what is there. Unreal decides in the end.
Needs Pillow, and node with Playwright.
"""
import json
import math
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageFilter

import grade
import sky

HERE = Path(__file__).resolve().parent
WORDS = {"float2": "vec2", "float3": "vec3", "float4": "vec4", "lerp": "mix", "frac": "fract"}
WIDE, HIGH = 960, 540

PAGE = """<!DOCTYPE html><canvas id=c width=%d height=%d></canvas><script>
const gl = c.getContext("webgl2", {preserveDrawingBuffer: true}), stop = (w) => { window.wrong = w; throw Error(w); };
const CODE = %s, p = gl.createProgram();
for (const [k, t] of [[gl.VERTEX_SHADER, "in vec2 a;void main(){gl_Position=vec4(a,0,1);}"], [gl.FRAGMENT_SHADER, CODE]]) {
  const s = gl.createShader(k); gl.shaderSource(s, "#version 300 es\\nprecision highp float;\\n" + t); gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) stop(gl.getShaderInfoLog(s)); gl.attachShader(p, s); }
gl.linkProgram(p); gl.useProgram(p); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1,-1,3,-1,-1,3]), gl.STATIC_DRAW); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0,2,gl.FLOAT,false,0,0);
window.draw = (all) => { for (const [n, v] of Object.entries(all)) { const u = gl.getUniformLocation(p, n);
  if (u) v.length ? gl["uniform" + v.length + "fv"](u, v) : gl.uniform1f(u, v); }
  gl.drawArrays(gl.TRIANGLES, 0, 3); return c.toDataURL("image/png"); };
(async () => { const i = await createImageBitmap(await (await fetch("clouds.png")).blob(), {colorSpaceConversion: "none"});
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture()); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, i); gl.generateMipmap(gl.TEXTURE_2D); window.ready = true; })();
</script>"""

RUN = """const {chromium} = require("playwright"), fs = require("fs"), out = process.argv[2];
(async () => { const b = await chromium.launch({args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"]}), g = await b.newPage();
g.on("pageerror", (e) => console.error(String(e)));
await g.route("**/*", (r) => { const f = out + "/" + r.request().url().split("/").pop(); r.fulfill({body: fs.readFileSync(f), contentType: f.endsWith("html") ? "text/html" : "image/png"}); });
await g.goto("http://sky.test/page.html"); await g.waitForFunction("window.ready || window.wrong", null, {timeout: 30000});
for (const [n, all] of Object.entries(JSON.parse(fs.readFileSync(out + "/scenes.json")))) { const d = await g.evaluate((a) => window.draw(a), all);
  fs.writeFileSync(out + "/" + n + ".png", Buffer.from(d.split(",")[1], "base64")); }
await b.close(); })().catch((e) => { console.error(e); process.exit(1); });"""


def shader():
    words = "".join(f"#define {a} {b}\n" for a, b in WORDS.items())
    return words + """#define saturate(x) clamp(x, 0.0, 1.0)
#define atan2(y, x) atan(y, x)
#define Texture2DSample(T, S, UV) texture(T, UV)
#define Texture2DSampleBias(T, S, UV, B) texture(T, UV, B)
#define Texture2DSampleLevel(T, S, UV, L) textureLod(T, UV, L)
out vec4 o; uniform sampler2D Tex; uniform vec3 ToSun, ToGlow, SunLux, Around, Haze, Glow, Ahead, Zenith; uniform float Cover, High, Wind, Night, Moon, Shut, Time, Exposure;
vec3 paint(vec3 View, vec3 Air, vec3 Disk) {""" + sky.CODE + """}
void main() {
  vec2 p = (gl_FragCoord.xy / vec2(960.0, 540.0) * 2.0 - 1.0) * vec2(1.0, 0.5625);
  vec3 side = normalize(vec3(-Ahead.y, Ahead.x, 0.0)), e = normalize(Ahead + side * p.x + cross(Ahead, side) * p.y);
  float d = max(dot(e, ToSun), 0.0);
  vec3 air = mix(Zenith * 2.4 + Haze * 0.3, Zenith, pow(clamp(e.z, 0.0, 1.0), 0.45)) + SunLux * 0.03 * pow(d, 8.0);
  vec3 l = max(paint(e, air, SunLux * 40.0 * smoothstep(0.99996, 0.99998, d)), 0.0);
  // Kept as a square root of the light, so that eight bits are enough; look_preview.py makes the picture of it.
  o = vec4(sqrt(clamp(l * Exposure / 8.0, 0.0, 1.0)), 1.0);
}"""


def height(hour):
    """Of the sun in degrees and where it stands, or the moon's, as in crates/weather/src/day.rs."""
    if 5 <= hour < 21:
        return 48 * math.sin((hour - 5) / 16 * math.pi), 80 + (hour - 5) / 16 * 200
    part = ((hour - 21) % 24) / 8
    return max(42 * math.sin(part * math.pi), 15), 100 + part * 160


def scene(mood, clouds, towards, night):
    high, where = height(mood["hour"])
    h, a = math.radians(max(high, 1)), math.radians(where)
    look = math.radians(where + towards)
    rise = .12 if not night else .55
    ahead = [math.cos(look) * math.cos(rise), math.sin(look) * math.cos(rise), math.sin(rise)]
    lux = [c * mood["lux"] for c in mood["sun"]]
    zenith = [c * (.05 if not night else 1) * (mood["lux"] ** .5 / 4 if not night else 1) for c in ((.9, 2.2, 5.6) if not night else (.012, .022, .050))]
    around = [z * 1.5 + s * .035 for z, s in zip(zenith, lux)]
    return {"ToSun": [math.cos(h) * math.cos(a), math.cos(h) * math.sin(a), math.sin(h)], "Ahead": ahead, "ToGlow": [math.cos(h) * math.cos(a), math.cos(h) * math.sin(a), math.sin(h)], "SunLux": lux, "Zenith": zenith, "Around": around,
            "Haze": mood["fog"], "Glow": mood["glow"], "Cover": clouds["cover"], "High": clouds["high"], "Wind": 1.0, "Night": float(night), "Moon": float(night), "Shut": clouds.get("shut", 0.0), "Time": 300.0,
            "Exposure": 1.0}


def main():
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    light = json.loads((HERE.parent / "Data/light.json").read_text("utf-8"))
    moods = {f"{m['hour']:04.1f}": m for m in light["hours"]}
    moods["rain"] = {"hour": 12, **light["overcast"]}
    scenes, own = {}, {}
    for name, mood in moods.items():
        night = mood["hour"] < 5 or mood["hour"] >= 21
        clouds = {**light["sky"], **({"cover": .95, "shut": 1.0} if name == "rain" else {})}
        for word, turn in (("to", 12), ("from", 150)):
            scenes[f"{name}-{word}"], own[f"{name}-{word}"] = scene(mood, clouds, turn, night), mood
    (out / "scenes.json").write_text(json.dumps(scenes))
    (out / "page.html").write_text(PAGE % (WIDE, HIGH, json.dumps(shader())))
    (out / "clouds.png").write_bytes((HERE.parents[1] / "assets/sky/clouds.png").read_bytes())
    (out / "run.js").write_text(RUN)
    subprocess.run(["node", str(out / "run.js"), str(out)], check=True)

    def seen(mood):
        def one(r, g, b):
            line = grade.mix(grade.BACK, [grade.film(max(c, 0)) for c in grade.graded(grade.mix(grade.TO, [c * c * 8 for c in (r, g, b)]), mood)])
            return grade.palette(*(min(max(12.92 * c if c <= .0031308 else 1.055 * c ** (1 / 2.4) - .055, 0), 1) for c in line))
        return ImageFilter.Color3DLUT.generate(33, one)
    small = (WIDE // 2, HIGH // 2)
    sheet = Image.new("RGB", (small[0] * 2, small[1] * len(moods)))
    for n, name in enumerate(scenes):
        made = Image.open(out / f"{name}.png").convert("RGB").filter(seen(own[name]))
        made.save(out / f"{name}.jpg", quality=92)
        sheet.paste(made.resize(small), (n % 2 * small[0], n // 2 * small[1]))
    sheet.save(out / "skies.jpg", quality=90)
    still = {"exposure": light["exposure"] + .58, "contrast": light["contrast"] / 1.05, **light["grade"]}
    for file in sys.argv[2:]:
        before = Image.open(file).convert("RGB")
        after = before.filter(ImageFilter.Color3DLUT.generate(25, lambda r, g, b: grade.shown(r, g, b, still)))
        after.save(out / f"graded-{Path(file).stem}.jpg", quality=92)


if __name__ == "__main__":
    main()

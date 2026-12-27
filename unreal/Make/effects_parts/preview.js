// Takes the pictures of preview.py: node preview.js FOLDER still|film SCENE...
const { chromium } = require("playwright");
const fs = require("fs");
const http = require("http");
const path = require("path");

const [folder, how, ...scenes] = process.argv.slice(2);
const TYPES = { ".html": "text/html", ".png": "image/png" };

(async () => {
  const server = http.createServer((ask, answer) => {
    const file = path.join(folder, path.basename(ask.url));
    if (!fs.existsSync(file)) return answer.writeHead(404).end();
    answer.writeHead(200, { "Content-Type": TYPES[path.extname(file)] });
    answer.end(fs.readFileSync(file));
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  const browser = await chromium.launch({ args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on("console", (m) => console.log(m.text()));
  page.on("pageerror", (e) => { console.error(String(e)); process.exitCode = 1; });
  await page.goto(`http://127.0.0.1:${server.address().port}/page.html`);
  await page.waitForFunction("window.ready || window.wrong", null, { timeout: 60000 });
  const wrong = await page.evaluate("window.wrong");
  if (wrong) { console.error(wrong); process.exitCode = 1; }
  const save = async (name, scene, time) => {
    const data = await page.evaluate(([s, t]) => window.draw(s, t), [scene, time]);
    fs.writeFileSync(path.join(folder, name + ".jpg"), Buffer.from(data.split(",")[1], "base64"));
  };
  for (const scene of wrong ? [] : scenes) {
    if (how === "film") for (let n = 0; n < 144; n++) await save(`${scene}-${String(n + 1).padStart(3, "0")}`, scene, 100 + n / 24);
    else await save(scene, scene, Number(process.env.AT || 103.3));
  }
  await browser.close();
  server.close();
})();

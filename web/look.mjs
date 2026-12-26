// Opens the page, does what it is told, and saves pictures: for looking at what a browser
// shows. Prints, as JSON, what the page's video, its sockets and its storage were at the end
// (never an address whole: some carry the access token), and what its console said.
//
// usage: node look.mjs <shot directory> [--headed] [--engine=chromium|firefox|webkit]
//            [--profile=<directory>] [--forget=<name>,<name>] [--pad[=<name>]]
//            [--swap=<text>=<other text>] [--code=<file>] [--size=<wide>x<high>]
//            [--touch] [query=...] [step ...]
// --size is how big the page is, 1280x720 unless said: a narrow one shows what gives way.
// --touch is the page as a phone's browser has it: fingers and no pointer, an Android's
// name, more dots to a pixel. `tap:` steps touch it. With --size=915x412, a phone held wide.
// (Chromium only. The browser itself runs at those dots: told only to say so, it gives the
// page's canvas a pixel to a dot, and everything draws too big.)
// --profile keeps the browser's storage there between runs, a sign-in included.
// --forget takes kept values out of it before the page starts, e.g. series-tracks.
// --pad plugs in a pretend game controller, for `pad:` steps to press the buttons of;
// --pad=DualSense calls it that, for the page to print what such a one has on its buttons.
// --swap puts the one text for the other in what the server answers as JSON, to see how
// a name draws that the server has not: a long one, one in another writing.
// --code writes to that file the code the page shows for signing in with one, as the line
// a scripted run of the program prints (`check: code=...`): for whoever is to let it in.
// steps: key:<Key>   type:<text>   secret:<environment variable to type the value of>
//        click:<x>,<y>   move:<x>,<y>   wait:<ms>   shot:<name>   tap:<x>,<y>
//        swipe:<x>,<y>,<x>,<y>   a finger down at the first, drawn to the second, lifted
//        down:<x>,<y>   holds the pointer's button down there, for `move:` to drag, and
//        up:   lets it go
//        js:<expression>   run in the page; what it gives is printed under "answers"
//        pad:<button>   by its number in the standard layout: 0 the lower button, 1 the
//        right one, 9 start, 12 to 15 up, down, left and right
// Serve target/web first: python3 -m http.server 8787 --bind 127.0.0.1 --directory target/web
import { chromium, firefox, webkit } from "playwright";
import { mkdirSync, writeFileSync } from "node:fs";

const [shots, ...rest] = process.argv.slice(2);
const option = (name) => rest.find((arg) => arg.startsWith(`--${name}=`))?.split("=")[1];
const engine = option("engine") ?? "chromium";
const headed = rest.includes("--headed");
const query = rest.find((arg) => arg.startsWith("query="))?.slice(6) ?? "";
const steps = rest.filter((arg) => /^(key|type|secret|click|tap|swipe|move|down|up|wait|shot|pad|js):/.test(arg));
mkdirSync(shots, { recursive: true });

const [width, height] = (option("size") ?? "1280x720").split("x").map(Number);
const touch = rest.includes("--touch");
const launch = {
  headless: !headed,
  // Headless Chromium has no WebGPU adapter unless asked.
  args: [
    ...(engine === "chromium" ? ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-angle=metal"] : []),
    ...(touch ? ["--force-device-scale-factor=2.625", `--window-size=${width},${height}`] : []),
  ],
};
// A phone's page is as big as the browser's window, which was made that size above.
const viewport = headed || touch ? null : { width, height };
const phone = touch && {
  hasTouch: true,
  userAgent:
    "Mozilla/5.0 (Linux; Android 16; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Mobile Safari/537.36",
};
const browsers = { chromium, firefox, webkit }[engine];
const context = option("profile")
  ? await browsers.launchPersistentContext(option("profile"), { ...launch, viewport, ...phone })
  : await (await browsers.launch(launch)).newContext({ viewport, ...phone });
await context.addInitScript((names) => {
  for (const name of names) localStorage.removeItem(`blitfin.${name}`);
}, (option("forget") ?? "").split(",").filter(Boolean));
// Every time the page asks for the display to stay on is kept, with what the browser gave,
// to say at the end what came of each.
await context.addInitScript(() => {
  window.__locks = [];
  const locks = navigator.wakeLock;
  const ask = locks?.request.bind(locks);
  if (!ask) return;
  locks.request = (kind) => {
    const asked = { lock: null, refused: null };
    window.__locks.push(asked);
    return ask(kind).then(
      (lock) => (asked.lock = lock),
      (error) => {
        asked.refused = `refused: ${error.name}`;
        throw error;
      },
    );
  };
});
const [swapped, put] = option("swap") ? rest.find((arg) => arg.startsWith("--swap=")).slice(7).split("=") : [];
if (swapped) {
  await context.route(/\/(Items|UserItems|UserViews|Shows|Search)\b/, async (route) => {
    const response = await route.fetch();
    if (!(response.headers()["content-type"] ?? "").includes("json")) return route.fulfill({ response });
    await route.fulfill({ response, body: (await response.text()).replaceAll(swapped, put) });
  });
}
const pad = rest.find((arg) => arg === "--pad" || arg.startsWith("--pad="));
if (pad) {
  // What the page is told when it asks which controllers there are: one, of the standard
  // layout, whose buttons `window.__pad(button, down)` holds down and lets go.
  await context.addInitScript((called) => {
    const down = new Set();
    const buttons = Array.from({ length: 17 }, (_, index) => {
      const button = Object.create(GamepadButton.prototype);
      for (const name of ["pressed", "touched"]) Object.defineProperty(button, name, { get: () => down.has(index) });
      Object.defineProperty(button, "value", { get: () => (down.has(index) ? 1 : 0) });
      return button;
    });
    const pad = Object.create(Gamepad.prototype);
    const said = { id: `${called} (STANDARD GAMEPAD)`, index: 0, connected: true, mapping: "standard", axes: [0, 0, 0, 0], buttons };
    for (const [name, value] of Object.entries(said)) Object.defineProperty(pad, name, { get: () => value });
    Object.defineProperty(pad, "timestamp", { get: () => performance.now() });
    navigator.getGamepads = () => [pad, null, null, null];
    window.__pad = (button, held) => (held ? down.add(button) : down.delete(button));
  }, pad.split("=")[1] ?? "Pretend pad");
}
const page = context.pages()[0] ?? (await context.newPage());
const said = [];
if (option("code")) {
  page.on("response", async (response) => {
    if (!response.ok() || !new URL(response.url()).pathname.endsWith("/QuickConnect/Initiate")) return;
    writeFileSync(option("code"), `check: code=${(await response.json()).Code}\n`);
  });
}
page.on("console", (message) => said.push(`${message.type()}: ${message.text().slice(0, 300)}`));
page.on("pageerror", (error) => said.push(`pageerror: ${String(error).slice(0, 300)}`));
// Sockets by their path alone: the address of the server's carries the access token.
const sockets = [];
page.on("websocket", (socket) => {
  const seen = { path: new URL(socket.url()).pathname, received: 0, sent: 0, closed: false };
  sockets.push(seen);
  socket.on("framereceived", () => (seen.received += 1));
  socket.on("framesent", () => (seen.sent += 1));
  socket.on("close", () => (seen.closed = true));
});

const out = { engine, version: context.browser()?.version() };
try {
  await page.goto(`${process.env.PAGE ?? "http://127.0.0.1:8787"}/index.html?${query}`);
  await page.waitForSelector("canvas", { state: "attached", timeout: 60000 });
  await page.waitForTimeout(2500);
  for (const step of steps) {
    const [what, value] = [step.slice(0, step.indexOf(":")), step.slice(step.indexOf(":") + 1)];
    if (what === "key") await page.keyboard.press(value);
    if (what === "type") await page.keyboard.type(value, { delay: 30 });
    if (what === "secret") await page.keyboard.type(process.env[value] ?? "", { delay: 30 });
    if (what === "click") await page.mouse.click(...value.split(",").map(Number));
    if (what === "tap") await page.touchscreen.tap(...value.split(",").map(Number));
    if (what === "swipe") {
      const [x, y, toX, toY] = value.split(",").map(Number);
      const finger = await context.newCDPSession(page);
      const touch = (type, touchPoints) => finger.send("Input.dispatchTouchEvent", { type, touchPoints });
      await touch("touchStart", [{ x, y }]);
      for (let step = 1; step <= 12; step += 1) {
        await touch("touchMove", [{ x: x + ((toX - x) * step) / 12, y: y + ((toY - y) * step) / 12 }]);
        await page.waitForTimeout(16);
      }
      await touch("touchEnd", []);
    }
    if (what === "move") await page.mouse.move(...value.split(",").map(Number));
    if (what === "down") {
      await page.mouse.move(...value.split(",").map(Number));
      await page.mouse.down();
    }
    if (what === "up") await page.mouse.up();
    if (what === "pad") {
      await page.evaluate((button) => window.__pad(button, true), Number(value));
      await page.waitForTimeout(120);
      await page.evaluate((button) => window.__pad(button, false), Number(value));
      await page.waitForTimeout(180);
    }
    if (what === "wait") await page.waitForTimeout(Number(value));
    if (what === "js") (out.answers ??= []).push(await page.evaluate(value));
    if (what === "shot") await page.screenshot({ path: `${shots}/${value}.png` });
  }
  out.video = await page.evaluate(() => {
    const video = document.querySelector("video");
    return video && {
      at: video.currentTime,
      of: video.duration,
      paused: video.paused,
      size: `${video.videoWidth}x${video.videoHeight}`,
      subtitles: [...video.textTracks].map((track) => `${track.language}:${track.mode}:line ${track.cues?.[0]?.line ?? "-"}`),
      // Never the address itself: it may carry an access token.
      from: video.currentSrc.startsWith("blob:") ? "hls.js" : new URL(video.currentSrc || location.href).pathname.replace(/[0-9a-f]{32}/g, "<id>"),
      streams: ["AudioStreamIndex", "SubtitleStreamIndex"].map((name) => new URL(video.currentSrc || location.href).searchParams.get(name)),
    };
  });
  out.page = await page.evaluate(() => ({
    fullscreen: document.fullscreenElement?.tagName ?? null,
    canvases: document.querySelectorAll("canvas").length,
    videos: document.querySelectorAll("video").length,
    // Each time the page asked for the display to stay on: what came of it.
    awake: window.__locks.map((asked) => asked.refused ?? (asked.lock ? (asked.lock.released ? "let go" : "held") : "asked")),
    session: navigator.mediaSession?.playbackState ?? null,
    title: navigator.mediaSession?.metadata?.title ?? null,
  }));
  out.sockets = sockets;
  out.kept = await page.evaluate(() => Object.keys(localStorage).map((key) => key.split(":")[0]));
} catch (error) {
  out.error = String(error).slice(0, 400);
}
out.said = said.slice(0, 12);
console.log(JSON.stringify(out, null, 1));
await context.close();
await context.browser()?.close();

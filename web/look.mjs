// Opens the page, does what it is told, and saves pictures: for looking at what a browser
// shows. Prints, as JSON, what the page's video, its sockets and its storage were at the end
// (never an address whole: some carry the access token), and what its console said.
//
// usage: node look.mjs <shot directory> [--headed] [--engine=chromium|firefox|webkit]
//            [--profile=<directory>] [--forget=<name>,<name>] [query=...] [step ...]
// --profile keeps the browser's storage there between runs, a sign-in included.
// --forget takes kept values out of it before the page starts, e.g. series-tracks.
// --pad plugs in a pretend game controller, for `pad:` steps to press the buttons of.
// steps: key:<Key>   type:<text>   secret:<environment variable to type the value of>
//        click:<x>,<y>   move:<x>,<y>   wait:<ms>   shot:<name>
//        pad:<button>   by its number in the standard layout: 0 the lower button, 1 the
//        right one, 9 start, 12 to 15 up, down, left and right
// Serve target/web first: python3 -m http.server 8787 --bind 127.0.0.1 --directory target/web
import { chromium, firefox, webkit } from "playwright";
import { mkdirSync } from "node:fs";

const [shots, ...rest] = process.argv.slice(2);
const option = (name) => rest.find((arg) => arg.startsWith(`--${name}=`))?.split("=")[1];
const engine = option("engine") ?? "chromium";
const headed = rest.includes("--headed");
const query = rest.find((arg) => arg.startsWith("query="))?.slice(6) ?? "";
const steps = rest.filter((arg) => /^(key|type|secret|click|move|wait|shot|pad):/.test(arg));
mkdirSync(shots, { recursive: true });

const launch = {
  headless: !headed,
  // Headless Chromium has no WebGPU adapter unless asked.
  args: engine === "chromium" ? ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-angle=metal"] : [],
};
const viewport = headed ? null : { width: 1280, height: 720 };
const browsers = { chromium, firefox, webkit }[engine];
const context = option("profile")
  ? await browsers.launchPersistentContext(option("profile"), { ...launch, viewport })
  : await (await browsers.launch(launch)).newContext({ viewport });
await context.addInitScript((names) => {
  for (const name of names) localStorage.removeItem(`blitfin.${name}`);
}, (option("forget") ?? "").split(",").filter(Boolean));
if (rest.includes("--pad")) {
  // What the page is told when it asks which controllers there are: one, of the standard
  // layout, whose buttons `window.__pad(button, down)` holds down and lets go.
  await context.addInitScript(() => {
    const down = new Set();
    const buttons = Array.from({ length: 17 }, (_, index) => {
      const button = Object.create(GamepadButton.prototype);
      for (const name of ["pressed", "touched"]) Object.defineProperty(button, name, { get: () => down.has(index) });
      Object.defineProperty(button, "value", { get: () => (down.has(index) ? 1 : 0) });
      return button;
    });
    const pad = Object.create(Gamepad.prototype);
    const said = { id: "Pretend pad (STANDARD GAMEPAD)", index: 0, connected: true, mapping: "standard", axes: [0, 0, 0, 0], buttons };
    for (const [name, value] of Object.entries(said)) Object.defineProperty(pad, name, { get: () => value });
    Object.defineProperty(pad, "timestamp", { get: () => performance.now() });
    navigator.getGamepads = () => [pad, null, null, null];
    window.__pad = (button, held) => (held ? down.add(button) : down.delete(button));
  });
}
const page = context.pages()[0] ?? (await context.newPage());
const said = [];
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
    if (what === "move") await page.mouse.move(...value.split(",").map(Number));
    if (what === "pad") {
      await page.evaluate((button) => window.__pad(button, true), Number(value));
      await page.waitForTimeout(120);
      await page.evaluate((button) => window.__pad(button, false), Number(value));
      await page.waitForTimeout(180);
    }
    if (what === "wait") await page.waitForTimeout(Number(value));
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

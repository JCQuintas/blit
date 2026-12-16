// Measures the page beside Jellyfin's own web client in the same browser (PLAN.md §6.7: for
// knowing, with no figure to pass). For each: what a first visit fetches, how long until
// home has what it asks the server for, the memory the browser's processes hold at home and
// in a library, and how far apart frames come while that library is scrolled. Prints a
// table in Markdown.
//
// usage: node bench.mjs [--runs=3] [--library=Stacks] [--shots=<directory>]
// Build the page first (web/build.sh). Chromium without a window; the server and the user
// as for smoke.mjs. Each client signs in once, in a profile of its own under
// target/web-bench that is removed afterwards, and is measured as somebody coming back. --library is the one to
// scroll, by its name: it has to be the last at Blitfin's home, which is the one it opens.
// --shots saves pictures of the library before and after scrolling, to see that it moved.
import { chromium } from "playwright";
import { execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { mkdir, readFile, rm } from "node:fs/promises";
import { extname, join, normalize } from "node:path";

const option = (name) => process.argv.find((arg) => arg.startsWith(`--${name}=`))?.split("=")[1];
const runs = Number(option("runs") ?? 3);
const library = option("library") ?? "Stacks";
const shots = option("shots");
const server = process.env.BLITFIN_TEST_SERVER ?? "http://127.0.0.1:8096";
const user = process.env.BLITFIN_TEST_USER ?? "spike";
const password = process.env.BLITFIN_TEST_PASSWORD ?? "spike";

// The built page, on a port of this machine nobody else has.
const built = join(import.meta.dirname, "..", "target", "web");
const kinds = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const files = createServer(async (request, response) => {
  const path = normalize(new URL(request.url, "http://localhost").pathname);
  try {
    const body = await readFile(join(built, path === "/" ? "index.html" : path));
    response.writeHead(200, { "Content-Type": kinds[extname(path)] ?? "application/octet-stream" });
    response.end(body);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((ready) => files.listen(0, "127.0.0.1", ready));
const page_at = `http://127.0.0.1:${files.address().port}/index.html`;

const clients = {
  Blitfin: {
    at: page_at,
    own: (url) => url.host === new URL(page_at).host,
    sign_in: async (page) => {
      await page.waitForSelector("canvas", { state: "attached", timeout: 60000 });
      // The window is there before its first picture is. Nothing in the page says when.
      await page.waitForTimeout(2500);
      for (const [text, key] of [[server, "Tab"], [user, "Tab"], [password, "Enter"]]) {
        await page.keyboard.type(text, { delay: 20 });
        await page.keyboard.press(key);
      }
      const kept = () => Object.keys(localStorage).some((name) => name.startsWith("blitfin.secret.token"));
      await page.waitForFunction(kept, null, { timeout: 20000 });
    },
    // The last card at home is the server's folder of playlists, the one before it a library.
    open: async (page) => {
      for (const key of ["End", "ArrowLeft", "Enter"]) await page.keyboard.press(key);
    },
  },
  "Jellyfin Web": {
    at: `${server}/web/`,
    own: (url) => url.pathname.startsWith("/web/"),
    sign_in: async (page) => {
      // It shows the users it may show to pick from, or the form at once.
      const name = page.locator("#txtManualName");
      const typed = page.locator(".btnManual");
      await name.or(typed).first().waitFor({ state: "visible", timeout: 60000 });
      if (!(await name.isVisible())) await typed.click();
      await name.fill(user);
      await page.locator("#txtManualPassword").fill(password);
      await page.locator("#txtManualPassword").press("Enter");
      const kept = () => (localStorage.getItem("jellyfin_credentials") ?? "").includes("AccessToken");
      await page.waitForFunction(kept, null, { timeout: 20000 });
    },
    // Its name is in the page more than once, and not every time to be seen.
    open: async (page) => {
      await page.getByText(library, { exact: true }).filter({ visible: true }).first().click();
    },
  },
};

const start = async (profile) => {
  const context = await chromium.launchPersistentContext(profile, {
    // Chromium without a window has no WebGPU unless asked.
    args: ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-angle=metal"],
    viewport: { width: 1280, height: 720 },
  });
  const page = context.pages()[0] ?? (await context.newPage());
  // Nothing in either page says when a screen has what it asked the server for: it has when
  // nothing has been on its way for a moment.
  const seen = { asking: 0, last: Date.now(), pictures: 0, sizes: [] };
  page.on("request", () => {
    seen.asking += 1;
    seen.last = Date.now();
  });
  page.on("requestfinished", (request) => {
    const sized = request.sizes().then((sizes) => sizes.responseBodySize, () => 0);
    seen.sizes.push(sized.then((size) => [request.url(), size]));
  });
  for (const over of ["requestfinished", "requestfailed"]) {
    page.on(over, () => {
      seen.asking -= 1;
      seen.last = Date.now();
    });
  }
  page.on("response", (response) => {
    if (/\/Items\/[^/]+\/Images\//.test(new URL(response.url()).pathname)) seen.pictures += 1;
  });
  const quiet = async () => {
    while (seen.asking > 0 || Date.now() - seen.last < 800) await page.waitForTimeout(50);
    return seen.last;
  };
  return { context, page, seen, quiet };
};

// From asking for the page until home has its pictures and asks for nothing more.
const arrive = async ({ page, seen, quiet }, at) => {
  const asked = Date.now();
  await page.goto(at, { waitUntil: "commit" });
  while (seen.pictures === 0) {
    if (Date.now() - asked > 90000) throw new Error("home showed no picture in a minute and a half");
    await page.waitForTimeout(50);
  }
  return (await quiet()) - asked;
};

// What the browser's processes hold, in megabytes: the page's, the one that draws, and all.
const held = (profile) => {
  const listed = execFileSync("ps", ["-axo", "pid=,ppid=,rss=,command="], { encoding: "utf8", maxBuffer: 1 << 26 });
  const rows = listed.split("\n").map((line) => line.trim().match(/^(\d+)\s+(\d+)\s+(\d+)\s+(.*)$/)).filter(Boolean);
  const main = rows.find((row) => row[4].includes(`--user-data-dir=${profile}`) && !row[4].includes("--type="))?.[1];
  const sums = { page: 0, drawing: 0, all: 0 };
  for (const [, pid, parent, kilobytes, command] of rows) {
    if (!main || (pid !== main && parent !== main)) continue;
    const kind = command.match(/--type=([a-z-]+)/)?.[1];
    sums.all += kilobytes / 1024;
    if (kind === "renderer") sums.page += kilobytes / 1024;
    if (kind === "gpu-process") sums.drawing += kilobytes / 1024;
  }
  return sums;
};

// How far apart the page's frames come, in milliseconds, while the wheel turns over it.
const scrolled = async (page) => {
  await page.mouse.move(640, 400);
  await page.evaluate(() => {
    window.__frames = [];
    const tick = (at) => {
      window.__frames.push(at);
      window.__tick = requestAnimationFrame(tick);
    };
    window.__tick = requestAnimationFrame(tick);
  });
  for (let turn = 0; turn < 150; turn += 1) {
    await page.mouse.wheel(0, 40);
    await page.waitForTimeout(16);
  }
  const at = await page.evaluate(() => (cancelAnimationFrame(window.__tick), window.__frames));
  const apart = at.slice(1).map((time, index) => time - at[index]).sort((a, b) => a - b);
  const middle = apart[apart.length >> 1];
  return {
    middle,
    most: apart[Math.floor(apart.length * 0.95)],
    worst: apart.at(-1),
    late: (100 * apart.filter((gap) => gap > 1.5 * middle).length) / apart.length,
  };
};

const middle = (values) => [...values].sort((a, b) => a - b)[values.length >> 1];
const of = (rows, pick) => middle(rows.map(pick));
const megabytes = (bytes) => (bytes / 1e6).toFixed(2);

const table = { "": [] };
let failed = false;
let version = "";
for (const [name, client] of Object.entries(clients)) {
  const profile = join(import.meta.dirname, "..", "target", "web-bench", name.replaceAll(" ", "-"));
  await rm(profile, { recursive: true, force: true });
  await mkdir(profile, { recursive: true });
  let running;
  try {
    // Once, to be somebody the client knows.
    running = await start(profile);
    version = running.context.browser()?.version() ?? version;
    await running.page.goto(client.at);
    await client.sign_in(running.page);
    await running.quiet();
    await running.context.close();

    // A first visit, but for being signed in: nothing of the client's files is kept.
    running = await start(profile);
    const wire = await running.context.newCDPSession(running.page);
    await wire.send("Network.clearBrowserCache");
    const first = await arrive(running, client.at);
    if (shots) await running.page.screenshot({ path: `${shots}/${name.replaceAll(" ", "-")}-arrived.png` });
    const fetched = (await Promise.all(running.seen.sizes)).filter(([url]) => client.own(new URL(url)));
    await running.context.close();

    const back = [];
    for (let run = 0; run < runs; run += 1) {
      running = await start(profile);
      const until = await arrive(running, client.at);
      await running.page.waitForTimeout(3000);
      const home = held(profile);
      await client.open(running.page);
      await running.page.waitForTimeout(500);
      await running.quiet();
      await running.page.waitForTimeout(2000);
      const inside = held(profile);
      if (shots) await running.page.screenshot({ path: `${shots}/${name.replaceAll(" ", "-")}-${run}-before.png` });
      const frames = await scrolled(running.page);
      if (shots) await running.page.screenshot({ path: `${shots}/${name.replaceAll(" ", "-")}-${run}-after.png` });
      back.push({ until, home, inside, frames });
      await running.context.close();
    }

    const memory = (where) => ["page", "drawing", "all"].map((part) => of(back, (run) => run[where][part]).toFixed(0)).join(" / ");
    table[""].push(name);
    const row = (what, value) => (table[what] ??= []).push(value);
    row("a first visit fetches of the client itself", `${megabytes(fetched.reduce((sum, [, size]) => sum + size, 0))} MB in ${fetched.length} files`);
    row("until home has its pictures, on a first visit", `${(first / 1000).toFixed(2)} s`);
    row(`the same, coming back (the middle of ${runs})`, `${(of(back, (run) => run.until) / 1000).toFixed(2)} s`);
    row("memory at home: the page's process / the drawing one / the whole browser", `${memory("home")} MB`);
    row(`memory in the library "${library}"`, `${memory("inside")} MB`);
    row("frames while it is scrolled: the middle / 95 in 100 within / the worst", ["middle", "most", "worst"].map((part) => of(back, (run) => run.frames[part]).toFixed(1)).join(" / ") + " ms");
    row("frames more than half again as late as the middle one", `${of(back, (run) => run.frames.late).toFixed(1)} %`);
  } catch (error) {
    failed = true;
    console.error(`${name}: ${String(error).split("\n")[0].slice(0, 300)}`);
    if (shots) await running?.page.screenshot({ path: `${shots}/${name.replaceAll(" ", "-")}-failed.png` }).catch(() => {});
    await running?.context.close().catch(() => {});
  }
  // The profile has a sign-in in it.
  await rm(profile, { recursive: true, force: true });
}
files.close();

console.log(`Chromium ${version}, without a window, ${new Date().toISOString().slice(0, 10)}\n`);
console.log(`| | ${table[""].join(" | ")} |\n| --- | ${table[""].map(() => "---").join(" | ")} |`);
for (const [what, values] of Object.entries(table)) if (what) console.log(`| ${what} | ${values.join(" | ")} |`);
process.exit(failed ? 1 : 0);

// The page's smoke test (PLAN.md §5.6): hands out target/web, opens it in a browser without
// a window, signs in to a Jellyfin server, opens a library, plays something the server
// converts, and looks whether it moves. Says each step, and exits with 0 only if all held.
//
// usage: node smoke.mjs [--engine=chromium|firefox|webkit] [--item=<part of a name>]
// Build the page first (web/build.sh). The server is BLITFIN_TEST_SERVER, or the one of
// spikes/fixtures on this machine; the user BLITFIN_TEST_USER with BLITFIN_TEST_PASSWORD, or
// that server's first one, as crates/jellyfin/tests/live.rs has it. The item has to be one a
// browser does not take as it is: the default is an episode in a Matroska file.
// What plays is marked on the server as played that far, as by any client.
import { chromium, firefox, webkit } from "playwright";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";

const option = (name) => process.argv.find((arg) => arg.startsWith(`--${name}=`))?.split("=")[1];
const engine = option("engine") ?? "chromium";
const item = option("item") ?? "S02E02";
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

const browser = await { chromium, firefox, webkit }[engine].launch({
  // Chromium without a window has no WebGPU unless asked; without it the window falls back
  // to WebGL, which is as good for this.
  args: engine === "chromium" ? ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-angle=metal"] : [],
});
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 } })).newPage();
const broke = [];
page.on("pageerror", (error) => broke.push(String(error).slice(0, 300)));
// Nothing in the page says when a screen has what it asked the server for: it has when
// nothing has been on its way for a moment.
let [asking, last] = [0, Date.now()];
page.on("request", () => ([asking, last] = [asking + 1, Date.now()]));
for (const over of ["requestfinished", "requestfailed"]) page.on(over, () => ([asking, last] = [asking - 1, Date.now()]));
const quiet = async () => {
  while (asking > 0 || Date.now() - last < 800) await page.waitForTimeout(100);
};

let failed = false;
const step = async (name, what) => {
  try {
    console.log(`ok: ${name}${(await what()) ?? ""}`);
  } catch (error) {
    failed = true;
    console.log(`FAILED: ${name}: ${String(error).split("\n")[0].slice(0, 300)}`);
    throw error;
  }
};
const drawn = async () => {
  await page.waitForSelector("canvas", { state: "attached", timeout: 60000 });
  // The window is there before its first picture is. Nothing in the page says when.
  await page.waitForTimeout(2500);
};

try {
  await step("the page starts", async () => {
    await page.goto(page_at);
    await drawn();
    return ` (${browser.version()})`;
  });
  await step("signing in", async () => {
    await page.keyboard.type(server, { delay: 20 });
    await page.keyboard.press("Tab");
    await page.keyboard.type(user, { delay: 20 });
    await page.keyboard.press("Tab");
    await page.keyboard.type(password, { delay: 20 });
    await page.keyboard.press("Enter");
    const kept = () => Object.keys(localStorage).some((name) => name.startsWith("blitfin.secret.token"));
    await page.waitForFunction(kept, null, { timeout: 20000 });
    await quiet();
  });
  await step("opening a library", async () => {
    // The last card at home is the server's folder of playlists, the one before it a library.
    const asked = page.waitForResponse((response) => {
      const url = new URL(response.url());
      const names = [...url.searchParams.keys()].map((name) => name.toLowerCase());
      return url.pathname.endsWith("/Items") && names.includes("parentid");
    }, { timeout: 20000 });
    for (const key of ["End", "ArrowLeft", "Enter"]) await page.keyboard.press(key);
    const answer = await asked;
    if (!answer.ok()) throw new Error(`the server said ${answer.status()}`);
    return `: ${(await answer.json()).TotalRecordCount} items`;
  });
  await step("playing what the server converts", async () => {
    await page.goto(`${page_at}?item=${encodeURIComponent(item)}`);
    await drawn();
    await page.waitForFunction(() => document.querySelector("video")?.currentTime > 0.5, null, { timeout: 45000 });
    const seen = () => {
      const video = document.querySelector("video");
      const from = video.currentSrc.startsWith("blob:") ? "hls.js" : new URL(video.currentSrc).pathname.split(".").pop();
      return { at: video.currentTime, from, size: `${video.videoWidth}x${video.videoHeight}` };
    };
    const first = await page.evaluate(seen);
    await page.waitForTimeout(2000);
    const then = await page.evaluate(seen);
    if (!["hls.js", "m3u8"].includes(then.from)) throw new Error(`it came as it is (${then.from}), not as a stream`);
    if (!(then.at > first.at + 1)) throw new Error(`it stood still at ${then.at} s`);
    return `: ${then.size} by ${then.from === "m3u8" ? "the browser's own HLS" : then.from}, from ${first.at.toFixed(1)} s to ${then.at.toFixed(1)} s`;
  });
  await step("nothing broke in the page", async () => {
    if (broke.length) throw new Error(broke.join(" | "));
  });
} catch {
  failed = true;
}
await browser.close();
files.close();
process.exit(failed ? 1 : 0);

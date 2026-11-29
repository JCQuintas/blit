// Browser driver for the web spike. Prints one JSON line with what it observed.
//
// usage: node drive.mjs <chromium|firefox|webkit> <player|input|transparent> <shotDir> [--headed] [--chrome] [name=value ...]
//   --headed: real window, no viewport emulation (real devicePixelRatio)
//   --chrome: with chromium, drive the installed Google Chrome instead of Playwright's build
//   player: name=value pairs become page query parameters (src=..., hls=js, backend=webgl, opaque=1)
// Serve spikes/web/dist first:  python3 -m http.server 8787 --bind 127.0.0.1 --directory spikes/web/dist
import { chromium, firefox, webkit } from "playwright";
import { mkdirSync } from "node:fs";

const [engine, page_, shotDir, ...rest] = process.argv.slice(2);
const headed = rest.includes("--headed");
const params = new URLSearchParams(rest.filter((arg) => arg.includes("=")).map((arg) => {
  const at = arg.indexOf("=");
  return [arg.slice(0, at), arg.slice(at + 1)];
}));
const base = process.env.SPIKE_BASE ?? "http://127.0.0.1:8787";
const label = [engine, page_, params.get("hls"), params.get("backend"), params.has("opaque") ? "opaque" : null,
  (params.get("src") ?? "").includes(".m3u8") ? "hls" : null].filter(Boolean).join("-");
mkdirSync(shotDir, { recursive: true });

const launchers = { chromium, firefox, webkit };
const browser = await launchers[engine].launch({
  headless: !headed,
  channel: rest.includes("--chrome") ? "chrome" : undefined,
  // Headless Chromium has no WebGPU adapter unless asked; real Chrome needs none of this.
  args: engine === "chromium" ? ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-angle=metal"] : [],
});
// Headed: no viewport emulation. Emulating a 1x viewport on a 2x display makes devicePixelRatio
// disagree with the device-pixel sizes ResizeObserver reports, and GPUI then lays out at half size.
const context = await browser.newContext({ viewport: headed ? null : { width: 1280, height: 720 } });
const page = await context.newPage();
const consoleErrors = [];
page.on("console", (message) => message.type() === "error" && consoleErrors.push(message.text().slice(0, 300)));
page.on("pageerror", (error) => consoleErrors.push(`pageerror: ${String(error).slice(0, 300)}`));

const out = { label, engine, headed, version: browser.version() };
const viewport = () => page.evaluate(() => ({ width: innerWidth, height: innerHeight, dpr: devicePixelRatio }));
const shot = (name) => page.screenshot({ path: `${shotDir}/${label}-${name}.png` });
const settle = (ms) => page.waitForTimeout(ms);
const backend = () => page.evaluate(() => {
  const canvas = document.querySelector("canvas");
  // getContext returns the existing context only for the type the canvas was created with.
  return canvas ? (canvas.getContext("webgpu") ? "webgpu" : canvas.getContext("webgl2") ? "webgl2" : "unknown") : "no canvas";
});

try {
  if (page_ === "transparent") {
    // Minimal reproduction: does the striped page background show through the GPUI canvas?
    await page.goto(`${base}/transparent.html?${params}`);
    await page.waitForSelector("canvas", { state: "attached", timeout: 30000 });
    await settle(2500);
    out.backend = await backend();
    out.alphaMode = await page.evaluate(
      () => document.querySelector("canvas").getContext("webgpu")?.getConfiguration?.().alphaMode ?? null,
    );
    await shot("page");
  } else if (page_ === "player") {
    await page.goto(`${base}/index.html?${params}`);
    await page.waitForFunction(() => window.__spike?.readyMs > 0, null, { timeout: 30000 });
    out.readyMs = Math.round(await page.evaluate(() => window.__spike.readyMs));
    out.backend = await backend();
    out.mode = await page.evaluate(() => window.__spike.mode);
    out.nativeHls = await page.evaluate(() => window.__spike.nativeHls);
    out.webgpuAvailable = await page.evaluate(() => "gpu" in navigator);

    // Playback: timeupdate must advance.
    const video = page.locator("video");
    await page.waitForFunction(() => document.querySelector("video").currentTime > 1, null, { timeout: 45000 });
    const t0 = await video.evaluate((v) => v.currentTime);
    await settle(1500);
    const t1 = await video.evaluate((v) => v.currentTime);
    out.timeAdvances = t1 > t0 + 1;
    out.videoSize = await video.evaluate((v) => `${v.videoWidth}x${v.videoHeight}`);
    await shot("1-playing");

    // Pointer events reach GPUI while the video plays: GPUI's Pause button, then the video area.
    const { width, height, dpr } = await viewport();
    out.viewport = `${width}x${height}@${dpr}x`;
    await page.mouse.click(50, height - 28);
    await settle(400);
    out.pauseButton = { paused: await video.evaluate((v) => v.paused), clicks: await page.evaluate(() => window.__spike.clicks) };
    await shot("2-paused");
    await page.mouse.click(width / 2, height / 3);
    await settle(400);
    out.clickOnVideo = { paused: await video.evaluate((v) => v.paused), clicks: await page.evaluate(() => window.__spike.clicks) };

    // Seek through GPUI's seek bar (click at ~50% of the bar).
    const barWidth = width - 3 * 12 - 120;
    await page.mouse.click(12 + barWidth / 2, height - 64);
    await settle(1200);
    out.seek = await video.evaluate((v) => ({ currentTime: Math.round(v.currentTime), duration: Math.round(v.duration) }));

    // Fullscreen of the whole page (video + canvas), triggered from a GPUI click handler.
    await page.evaluate(() => {
      window.__fsEvents = [];
      for (const type of ["fullscreenchange", "fullscreenerror"]) {
        document.addEventListener(type, () => window.__fsEvents.push(type));
      }
    });
    await page.mouse.click(width - 60, height - 28);
    await settle(headed ? 3000 : 1200); // a real macOS window animates into its own Space
    out.fullscreen = await page.evaluate(() => ({
      request: window.__spike.fullscreenRequest ?? null,
      element: document.fullscreenElement ? document.fullscreenElement.tagName : null,
      events: window.__fsEvents,
      viewport: `${innerWidth}x${innerHeight}`,
    }));
    await shot("3-fullscreen");
    await page.evaluate(() => document.fullscreenElement && document.exitFullscreen());
  } else {
    await page.goto(`${base}/input.html`);
    await page.waitForSelector("canvas", { state: "attached", timeout: 30000 });
    await settle(2500);
    out.backend = await backend();
    await shot("1-initial");
    const { width, height } = await viewport();
    const at = (params.get("at") ?? `${width / 2},${height / 2}`).split(",").map(Number);
    await page.mouse.click(at[0], at[1]);
    await settle(300);
    out.focused = await page.evaluate(() => document.activeElement?.tagName);
    await page.keyboard.type("hello Blitfin", { delay: 20 });
    await settle(400);
    out.mirrorAfterTyping = await page.evaluate(() => document.querySelector("textarea")?.value);
    await shot("2-typed");

    // Synthetic IME composition on GPUI's hidden textarea (a real IME cannot be automated here).
    out.ime = await page.evaluate(async () => {
      const area = document.querySelector("textarea");
      if (!area) return "no textarea";
      const fire = (type, data) => area.dispatchEvent(new CompositionEvent(type, { data, bubbles: true }));
      const input = (data, composing) => {
        area.setRangeText(data, area.selectionStart, area.selectionEnd, "end");
        area.dispatchEvent(new InputEvent("input", { data, inputType: "insertCompositionText", isComposing: composing, bubbles: true }));
      };
      fire("compositionstart", "");
      fire("compositionupdate", "に");
      input("に", true);
      await new Promise((resolve) => setTimeout(resolve, 100));
      fire("compositionend", "に");
      await new Promise((resolve) => setTimeout(resolve, 200));
      return area.value;
    });
    await settle(300);
    await shot("3-ime");
  }
} catch (error) {
  out.error = String(error).slice(0, 400);
  await shot("error").catch(() => {});
}
out.consoleErrors = consoleErrors.slice(0, 5);
console.log(JSON.stringify(out));
await browser.close();

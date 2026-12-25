// Two people watch together (docs/decisions/0071): hands out target/web, opens it in two
// browsers without windows, signs a user of the test server in to each, has the one start a
// group and the other join it, and looks whether what either does plays for both, at one
// place. Says each step, and exits with 0 only if all held.
//
// usage: node together.mjs [--shots=<folder for pictures>] [--item=<what to search for>]
//            [--added=<what is put after it>] [--trace]
// --trace says where both are, and how fast each plays, whenever it looks.
// Build the page first (web/build.sh). The server is BLITFIN_TEST_SERVER, or the one of
// spikes/fixtures on this machine; its users BLITFIN_TEST_USER with BLITFIN_TEST_PASSWORD and
// BLITFIN_TEST_GUEST with BLITFIN_TEST_GUEST_PASSWORD, or the two that
// spikes/fixtures/jellyfin_setup.py makes: a group's members are users, so it takes two.
// The server must have no group when this starts. The item has to be minutes long, and one
// a browser takes as it is. What plays is marked on the server as played that far.
import { chromium } from "playwright";
import { createServer } from "node:http";
import { mkdirSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";

const option = (name) => process.argv.find((arg) => arg.startsWith(`--${name}=`))?.split("=")[1];
const shots = option("shots");
const trace = process.argv.includes("--trace");
const began = Date.now();
const item = option("item") ?? "Spike Long";
// What is put after it: something else, and shorter, which is how it is told from it.
const added = option("added") ?? "Spike 1080p";
const server = process.env.BLITFIN_TEST_SERVER ?? "http://127.0.0.1:8096";
const people = [
  [process.env.BLITFIN_TEST_USER ?? "spike", process.env.BLITFIN_TEST_PASSWORD ?? "spike"],
  [process.env.BLITFIN_TEST_GUEST ?? "guest", process.env.BLITFIN_TEST_GUEST_PASSWORD ?? "guest-69e92ddc"],
];
if (shots) mkdirSync(shots, { recursive: true });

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

const browser = await chromium.launch({
  // Chromium without a window has no WebGPU unless asked.
  args: ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-angle=metal"],
});
const [broke, warned] = [[], []];

// One who watches: a page of their own. Called by its place, not by the user's name.
const member = async (called) => {
  const context = await browser.newContext({ viewport: { width: 960, height: 540 } });
  // Every time subtitles say that the lines that show changed. A page that answers that by
  // placing the lines anew is told so again, without end, and keeps no time meanwhile.
  await context.addInitScript(() => {
    window.__lines = 0;
    addEventListener("cuechange", () => (window.__lines += 1), true);
  });
  const page = await context.newPage();
  page.on("pageerror", (error) => broke.push(`${called}: ${String(error).slice(0, 300)}`));
  // What the page warned of, without addresses: one may carry an access token.
  page.on("console", (message) => {
    if (!["warning", "error"].includes(message.type())) return;
    warned.push(`${called}: ${message.text().replace(/\w+:\/\/\S+/g, "<address>").slice(0, 200)}`);
  });
  // Nothing in the page says when a screen has what it asked the server for: it has when
  // nothing has been on its way for a moment.
  let [asking, last] = [0, Date.now()];
  page.on("request", () => ([asking, last] = [asking + 1, Date.now()]));
  // What it asked of the server's groups since this was last looked at.
  const asked = [];
  page.on("request", (request) => {
    const [, what] = new URL(request.url()).pathname.split("/SyncPlay/");
    if (what) asked.push(what);
  });
  for (const over of ["requestfinished", "requestfailed"]) page.on(over, () => ([asking, last] = [asking - 1, Date.now()]));
  return {
    page,
    asked: () => asked.splice(0).join(" "),
    quiet: async () => {
      while (asking > 0 || Date.now() - last < 800) await page.waitForTimeout(100);
    },
    press: async (...keys) => {
      for (const key of keys) {
        await page.keyboard.press(key);
        await page.waitForTimeout(150);
      }
    },
    // The answer to what the page asks of the server's groups next, by the end of its path.
    asks: async (what) => {
      const ends = (response) => new URL(response.url()).pathname.endsWith(`/SyncPlay/${what}`);
      const answer = await page.waitForResponse(ends, { timeout: 20000 });
      if (!answer.ok()) throw new Error(`the server said ${answer.status()} to ${what}`);
      return answer;
    },
    video: () =>
      page.evaluate(() => {
        const video = document.querySelector("video");
        return video && { at: video.currentTime, paused: video.paused, rate: video.playbackRate, lasts: video.duration };
      }),
    shot: async (name) => shots && (await page.screenshot({ path: join(shots, `${name}-${called}.png`) })),
  };
};
const members = [await member("first"), await member("second")];
const [first, second] = members;

// Where both are, asked at one moment, once that `holds` of the two: nothing in the page
// says when what the group was told has happened.
const both = async (holds, within = 45000) => {
  const until = Date.now() + within;
  let seen;
  do {
    seen = await Promise.all(members.map((one) => one.video()));
    if (trace) {
      const says = (video) => (video ? `${video.at.toFixed(2)}${video.paused ? " paused" : ""} x${video.rate}` : "-");
      console.log(`  ${((Date.now() - began) / 1000).toFixed(1)} s: ${seen.map(says).join(" | ")}   asked: ${members.map((one) => one.asked()).join(" | ")}`);
    }
    if (holds(...seen)) return seen;
    await first.page.waitForTimeout(200);
  } while (Date.now() < until);
  throw new Error(`it did not come to that: ${JSON.stringify(seen)}`);
};
const plays = (video, from = 0) => video && !video.paused && video.at > from;
const stands = (video) => video && video.paused;
// Both play, and after a while to get into step are at one place: how far apart, said.
const together = async (from) => {
  await both((one, other) => plays(one, from) && plays(other, from));
  if (trace) await both(() => false, 6000).catch(() => {});
  else await first.page.waitForTimeout(6000);
  const [one, other] = await both((one, other) => plays(one, from) && plays(other, from));
  const apart = Math.abs(one.at - other.at);
  if (apart > 0.5) throw new Error(`they are ${apart.toFixed(2)} s apart, at ${one.at.toFixed(1)} s and ${other.at.toFixed(1)} s`);
  return [Math.min(one.at, other.at), `: both at ${one.at.toFixed(1)} s, ${Math.round(apart * 1000)} ms apart`];
};
// The list of more, and in it the row about watching together: the fifth from its end.
const about = ["m", "End", "ArrowUp", "ArrowUp", "ArrowUp", "ArrowUp", "ArrowUp", "Enter"];

let failed = false;
const step = async (name, what) => {
  try {
    console.log(`ok: ${name}${(await what()) ?? ""}`);
  } catch (error) {
    failed = true;
    console.log(`FAILED: ${name}: ${String(error).split("\n")[0].slice(0, 300)}`);
    for (const one of members) await one.shot("failed");
    for (const line of warned.slice(-8)) console.log(`  ${line}`);
    throw error;
  }
};

let at = 0;
try {
  await step("two sign in", async () => {
    for (const [index, one] of members.entries()) {
      await one.page.goto(page_at);
      await one.page.waitForSelector("canvas", { state: "attached", timeout: 60000 });
      // The window is there before its first picture is. Nothing in the page says when.
      await one.page.waitForTimeout(2500);
      const [name, password] = people[index];
      await one.page.keyboard.type(server, { delay: 20 });
      await one.page.keyboard.press("Tab");
      await one.page.keyboard.type(name, { delay: 20 });
      await one.page.keyboard.press("Tab");
      await one.page.keyboard.type(password, { delay: 20 });
      await one.page.keyboard.press("Enter");
      const kept = () => Object.keys(localStorage).some((name) => name.startsWith("blitfin.secret.token"));
      await one.page.waitForFunction(kept, null, { timeout: 20000 });
      await one.quiet();
    }
  });
  await step("one starts a group", async () => {
    const listed = first.asks("List");
    await first.press(...about);
    if ((await (await listed).json()).length) throw new Error("the server has a group already");
    const made = first.asks("New");
    await first.press("Enter");
    await made;
    await first.page.waitForTimeout(800);
    await first.shot("1-started");
  });
  await step("the other finds it and joins", async () => {
    const listed = second.asks("List");
    await second.press(...about);
    const groups = await (await listed).json();
    if (groups.length !== 1) throw new Error(`${groups.length} groups are listed`);
    await second.page.waitForTimeout(500);
    await second.shot("2-groups");
    const joined = second.asks("Join");
    await second.press("ArrowDown", "Enter");
    await joined;
    await second.page.waitForTimeout(1000);
    for (const one of members) await one.shot("3-joined");
  });
  await step("what one picks plays for both", async () => {
    await first.press("/");
    await first.page.keyboard.type(item, { delay: 30 });
    // The search waits for the typing to stop before it asks.
    await first.page.waitForTimeout(1200);
    await first.quiet();
    await first.shot("4a-found");
    // Onto the first that was found, and to its page.
    await first.press("ArrowDown", "Enter");
    await first.quiet();
    await first.shot("4b-page");
    const queued = first.asks("SetNewQueue");
    await first.press("Enter");
    await queued;
    const [where, says] = await together(1);
    at = where;
    for (const one of members) await one.shot("4-playing");
    return says;
  });
  await step("one pauses, and both stand", async () => {
    await first.press("Space");
    const [one, other] = await both((one, other) => stands(one) && stands(other));
    const apart = Math.abs(one.at - other.at);
    if (apart > 0.5) throw new Error(`they stand ${apart.toFixed(2)} s apart`);
    at = Math.max(one.at, other.at);
    return `: at ${one.at.toFixed(1)} s, ${Math.round(apart * 1000)} ms apart`;
  });
  await step("the other plays, and both go on", async () => {
    await second.press("Space");
    const [where, says] = await together(at + 1);
    at = where;
    return says;
  });
  await step("the other skips ahead, and both are there", async () => {
    await second.press("ArrowRight");
    const [where, says] = await together(at + 8);
    at = where;
    return says;
  });
  await step("one leaves the player, and the other plays on unheld", async () => {
    const told = second.asks("SetIgnoreWait");
    await second.press("Escape");
    await told;
    await second.page.waitForTimeout(800);
    if (await second.video()) throw new Error("its player is still there");
    await second.shot("5-apart");
    // Nobody waits for the one who left: a skip plays on at once.
    await first.press("ArrowRight");
    const until = Date.now() + 20000;
    let seen;
    do {
      await first.page.waitForTimeout(200);
      seen = await first.video();
    } while (!plays(seen, at + 8) && Date.now() < until);
    if (!plays(seen, at + 8)) throw new Error(`it does not play on: ${JSON.stringify(seen)}`);
    at = seen.at;
    return `: at ${seen.at.toFixed(1)} s`;
  });
  await step("who left comes back to where the group is", async () => {
    // The list about the group: staying, watching what it plays, leaving.
    await second.press(...about);
    await second.page.waitForTimeout(400);
    await second.shot("6-about");
    const told = second.asks("SetIgnoreWait");
    await second.press("ArrowDown", "Enter");
    await told;
    const [where, says] = await together(at);
    at = where;
    return says;
  });
  await step("who leaves the group joins it again while it plays", async () => {
    await second.press("Escape");
    await second.page.waitForTimeout(600);
    await second.press(...about);
    const left = second.asks("Leave");
    await second.press("End", "Enter");
    await left;
    await second.page.waitForTimeout(1000);
    await first.shot("7-left");
    const listed = second.asks("List");
    await second.press(...about);
    await listed;
    await second.page.waitForTimeout(500);
    const joined = second.asks("Join");
    await second.press("ArrowDown", "Enter");
    await joined;
    const [where, says] = await together(at);
    at = where;
    for (const one of members) await one.shot("8-again");
    return says;
  });
  await step("one puts something after what plays, which plays on", async () => {
    // From the grid, so out of the player: nobody waits for this one meanwhile.
    const told = second.asks("SetIgnoreWait");
    await second.press("Escape");
    await told;
    await second.page.waitForTimeout(600);
    await second.press("/");
    await second.page.keyboard.type(added, { delay: 30 });
    await second.page.waitForTimeout(1200);
    await second.quiet();
    // To its page, where the list of more is about it: search, from the start, next, last.
    await second.press("ArrowDown", "Enter");
    await second.quiet();
    await second.press("m");
    await second.page.waitForTimeout(400);
    await second.shot("8b-more");
    first.asked();
    const queued = second.asks("Queue");
    await second.press("ArrowDown", "ArrowDown", "Enter");
    const how = (await queued).request().postDataJSON();
    if (how.Mode !== "QueueNext" || how.ItemIds.length !== 1) throw new Error(`asked for ${JSON.stringify(how)}`);
    await second.page.waitForTimeout(2500);
    await second.shot("8c-added");
    // Whoever watches is not held up by it: nothing is loaded anew there.
    const seen = await first.video();
    if (!plays(seen, at)) throw new Error(`what played does not play on: ${JSON.stringify(seen)}`);
    const asked = first.asked();
    if (/Ready|Buffering/.test(asked)) throw new Error(`the one who watches was held up: ${asked}`);
    at = seen.at;
    return `: on at ${seen.at.toFixed(1)} s`;
  });
  await step("the group's order and its going round are set from the lists about it", async () => {
    // What a page asked the server for, once the group has said it to all.
    const mode = async (one, what, keys) => {
      const asked = one.asks(what);
      await one.press(...keys);
      const said = (await asked).request().postDataJSON().Mode;
      await one.page.waitForTimeout(700);
      return said;
    };
    // In the grid: staying, watching what it plays, then the switch and the row that
    // goes round. The list stays, and says how it is.
    await second.press(...about);
    await second.page.waitForTimeout(400);
    const said = [await mode(second, "SetShuffleMode", ["ArrowDown", "ArrowDown", "Enter"])];
    said.push(await mode(second, "SetRepeatMode", ["ArrowDown", "Enter"]));
    await second.shot("8d-order");
    // The player's list knows it from the group, and goes on from there: back to the
    // order there was, and round to no repeating.
    await first.press("Shift+G");
    await first.page.waitForTimeout(400);
    await first.shot("8e-order-in-the-player");
    said.push(await mode(first, "SetShuffleMode", ["ArrowDown", "Enter"]));
    said.push(await mode(first, "SetRepeatMode", ["ArrowDown", "Enter"]));
    said.push(await mode(first, "SetRepeatMode", ["Enter"]));
    await first.shot("8f-as-it-was");
    await first.press("Escape");
    await second.press("Escape");
    const wanted = "Shuffle RepeatAll Sorted RepeatOne RepeatNone";
    if (said.join(" ") !== wanted) throw new Error(`asked for ${said.join(" ")}, not ${wanted}`);
    const seen = await first.video();
    if (!plays(seen, at)) throw new Error(`what played does not play on: ${JSON.stringify(seen)}`);
    return `: ${said.join(", ")}`;
  });
  await step("who put it there comes back, and what was added is what comes next", async () => {
    await second.press(...about);
    await second.page.waitForTimeout(400);
    const told = second.asks("SetIgnoreWait");
    await second.press("ArrowDown", "Enter");
    await told;
    [at] = await together(at);
    // The next, asked for in one player: both have it, which only what was added to the
    // queue of each could be.
    const next = first.asks("NextItem");
    await first.press("n");
    await next;
    const other = (video) => video && video.lasts < 200 && plays(video, 0.5);
    await both((one, another) => other(one) && other(another));
    const [where, says] = await together(1);
    at = where;
    for (const one of members) await one.shot("8g-next");
    return says;
  });
  await step("one leaves the group from its player, and plays on alone", async () => {
    // The list about the group, in the player: its key, and its last row, after the one
    // to stay and the two about how the group plays.
    await second.press("Shift+G");
    await second.page.waitForTimeout(400);
    for (const one of members) await one.shot("9-in-the-player");
    const left = second.asks("Leave");
    await second.press("ArrowDown", "ArrowDown", "ArrowDown", "Enter");
    await left;
    await second.page.waitForTimeout(1500);
    await second.shot("10-alone");
    // Its own again: a pause there is nothing to the other.
    await second.press("Space");
    await second.page.waitForTimeout(1500);
    const [one, other] = await Promise.all(members.map((each) => each.video()));
    if (!stands(other)) throw new Error(`it does not stand: ${JSON.stringify(other)}`);
    if (!plays(one, at)) throw new Error(`the group does not play on: ${JSON.stringify(one)}`);
    return `: the one at ${other.at.toFixed(1)} s, paused, the group at ${one.at.toFixed(1)} s`;
  });
  await step("the other leaves too, and the group is no more", async () => {
    for (const one of members) {
      await one.press("Escape");
      await one.page.waitForTimeout(600);
    }
    const left = first.asks("Leave");
    await first.press(...about, "End", "Enter");
    await left;
    await first.page.waitForTimeout(600);
    const listed = first.asks("List");
    await first.press(...about);
    const groups = await (await listed).json();
    if (groups.length) throw new Error(`${groups.length} groups are left`);
    await first.shot("11-none");
  });
  await step("nothing broke in either page, and none was kept busy by its subtitles", async () => {
    if (broke.length) throw new Error(broke.join(" | "));
    const lines = await Promise.all(members.map((one) => one.page.evaluate(() => window.__lines)));
    if (lines.some((changes) => changes > 1000)) throw new Error(`the lines that show changed ${lines.join(" and ")} times`);
    return `: the lines that show changed ${lines.join(" and ")} times`;
  });
} catch {
  failed = true;
}
await browser.close();
files.close();
process.exit(failed ? 1 : 0);

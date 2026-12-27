# Blitfin in a browser

Blitfin builds into a page: the same program as on the desktop, drawn into a canvas, with the
browser's own `<video>` under it in place of mpv (docs/decisions/0055). Blit does not: a page
is given no files to play by their paths.

## Building it

```sh
npm install --prefix web     # hls.js, and Playwright for the tests
web/build.sh                 # or `web/build.sh dev`: not optimized, built in a tenth of the time
```

That needs the `wasm32-unknown-unknown` target, which `rust-toolchain.toml` names, and
`wasm-bindgen-cli` of the very version `Cargo.lock` has for `wasm-bindgen` (0.2.129:
`cargo install wasm-bindgen-cli --version 0.2.129 --locked`).

`target/web` is the page, four files and its icon:

| file | what |
| --- | --- |
| `index.html` | the page: keeps the window's canvas over the video, loads the two below |
| `blitfin.js`, `blitfin_bg.wasm` | the program, and what `wasm-bindgen` wrote to start it |
| `hls.min.js` | hls.js, for browsers that read no HLS themselves (Firefox) |
| `icon.svg`, `icon.png` | the icon, as a drawing and as a picture (docs/decisions/0059); not counted below |

The build script says how big each is, as it is and gzipped. Hand them out compressed: the
program is 14 MB, and 4.4 MB gzipped (4.6 MB the whole page, 2026-12-16).

## Handing it out

Any web server that hands out files will do. `.wasm` has to go out as `application/wasm`.

```sh
python3 -m http.server 8787 --bind 127.0.0.1 --directory target/web
# then open http://127.0.0.1:8787/
```

Two things decide where it can live:

- **The page talks to the Jellyfin server from the browser.** A page from another address
  than the server's is answered only if the server allows that. Jellyfin does, for every
  address (seen on 12.4.0: `Access-Control-Allow-Origin: *` on its answers, pictures,
  subtitle files and streams alike), so the page may be handed out from anywhere. A proxy in
  front of the server that takes those headers away breaks it.
- **A page that came over `https` may not talk to a server over `http`** (browsers call that
  mixed content, and refuse), except on the same machine (`localhost`). With the server
  behind `https`, as it should be outside a home, hand the page out over `https` too: most
  simply from the same proxy, under a path of its own.

Some of what a browser offers it offers only to pages that came over `https` or from
`localhost`: keeping the display on while something plays is one. The page does without
where that is refused.

## As a container

A release also sends the page as an image with nginx in it (docs/decisions/0079), for
whoever has no web server and runs things in containers:

```sh
podman run -d --name blitfin -p 8080:80 ghcr.io/jcquintas/blitfin     # or docker
# then open http://localhost:8080/
```

`latest` is the last release, and each has its version for a tag (`:<version>`). It is the page
and nothing else: it knows of no Jellyfin server, keeps nothing, and needs no folder and
no setting. The two points above hold for it as for any other place the page is handed
out from: with the server behind `https`, put the container behind the same proxy. A newer
image is taken by the browser at its next visit, with nothing to clear.

To make the image from a checkout, from the repository's root:

```sh
web/build.sh
podman build -f tools/package/web/Dockerfile -t blitfin .
```

## As an Android app

The same files go inside an app for Android phones and televisions, which shows them in
the system's WebView (docs/decisions/0080; `docs/building.md` says how it is made). The
app stands in for the browser where a WebView has none of its own: it hands out the
files as `http://localhost/` (safe by its name, and plain `http` as a server at home is),
takes "back" for `escape`, keeps the display on while something plays, makes room for
the system's keyboard, and brings it for a remote's middle key on a field
(docs/decisions/0081). The page learns of the app by `blitfinApp` on its
window, and asks it to be left, when somebody goes back from home, and on a phone to
stand the screen on its side for what plays (docs/decisions/0085).

## As an iOS app

And inside an app for iPhone and iPad, in the system's WKWebView (docs/decisions/0083;
`docs/building.md` says how it is made; it has run in Xcode's simulator only so
far, and a release has it as a file nobody signed, docs/decisions/0084). There the files go by a scheme of the app's own, `blitfin://localhost/`, which
counts as safe and may still ask a server over plain http. The page stands inside what
the screen's corners and its notch leave, a finger drawn in from the left edge is its
`escape`, and the display stays on while something plays. The page finds `blitfinApp`
there as well. When iOS ends the process the page runs in, the app starts the page again.

In either app the player has no line for the volume: the device has keys for it. On a
phone its bar ends in a button that turns the screen on its side, and nothing in either
offers to say what the keys do (docs/decisions/0085). A phone held upright is a narrow
window, in an app or in a browser, and the screens are laid out for one
(docs/decisions/0086), with the bar along the bottom. Under a finger nothing is selected:
the white line and the lit row are for the keys, a controller and a pointer
(docs/decisions/0087), and in the player a touch on the picture brings the controls
without pausing (docs/decisions/0088).

A browser's own way back, its button or a phone's edge, goes back in Blitfin
(docs/decisions/0089; `crates/platform/src/back.rs`): the page puts a place into the
browser's history for each step in from the first screen, all under the one address,
and presses the key that goes back when the browser goes back one. From the first
screen it leaves the page, as it should. Forward leads nowhere. A browser without a
window has no such button: `js:history.back()` among `look.mjs`'s steps is what there
is, and `js:history.state` says how many steps in the browser has the page (`blitfin`).

## What the address can say

What the desktop program takes on its command line, the page takes in its address, without
the dashes:

```
https://media.example/blitfin/?server=https://media.example&user=someone
https://media.example/blitfin/?item=part of a name
```

`server` and `user` fill in the form; `item` plays that at once when somebody is signed in.
There is nothing for a password, and there will not be: an address is kept in the browser's
history and shown in too many places.

## What is kept, and where

In the browser's storage for the page's address (`localStorage`), which stays until the user
clears it:

- under `blitfin.`: what the desktop keeps in its settings folder (the servers and users
  signed in to, the quality limit, the order of libraries, what was picked for each series);
- under `blitfin.secret.`: the access token of each user signed in.

A browser has no keychain to give a page. What is kept there can be read by **any script
that runs in a page of the same address** (the same scheme, host and port), and by anybody
at the machine with the browser's own tools. So:

- hand the page out from an address that hands out nothing else that runs scripts, or only
  what is trusted as much as the server itself. Under a path of the Jellyfin server's own
  address the server's web client and its plugins are such scripts: they hold a token of
  their own there already;
- on a machine that is shared, sign out when done (the face at the top right, then "Sign out"): that takes the token
  out of the page's storage and ends it on the server.

The token also goes into two kinds of address, because a page cannot send it otherwise: the
server's socket (`/socket?ApiKey=…`, where a page sets no headers) and a conversion's
playlist, which the server itself writes with the token in it. Neither is logged or shown by
the program. The file of something played as it is, its subtitle files and all pictures are
asked for without it.

Pictures are not kept by the page itself: the server says of each that it may be kept for a
year, and the browser does.

What the server answered about home, a library or an item is kept in the page's memory, to
show at once the next time while it is asked again (docs/decisions/0072): for as long as
the page is open, and not between two openings of it.

## What is different from the desktop

- **What plays as it is depends on the browser**, which is asked format by format. A
  Matroska file is converted for every browser (repackaged, mostly, with the video left as
  it is), HEVC and AC-3 for most. The heading over the picture says which.
- **A browser plays the first audio of a file** and shows none of the subtitles inside it.
  Other audio is asked of the server, as a conversion with that one in it; subtitles of text
  come as files beside the video, and ones that are pictures (a disc's) drawn into a
  conversion's picture. The lists in the player offer all of it as on the desktop.
- **Subtitles look as the browser draws them**: its letters, or the system's setting for
  captions (Safari). Styled ones (ASS) lose their styling: the server makes plain text of
  them.
- **One item does not run into the next without a gap**: the next is opened when the one
  before it ends.
- **Sound starts only after the user did something in the page** (a key, a click), by the
  browser's rule about pages that play by themselves. `?item=` in a tab just opened may
  stand still until then: the bar says paused.
- **Servers are not found on the local network**: a page cannot ask around. The address has
  to be typed, or come with the page's own address.
- **No sound passed on undecoded, no small window above the others.**
- **Full screen is the page's** (`f`, a double click, the button): the browser may say so in
  a line of its own for a moment, and leaves it on escape.
- **Firefox shows a button of its own over videos** ("Pop out this video"). It is the
  browser's, and can be switched off in its settings.
- **Game controllers** work as the browser reports them, once a button was pressed with the
  page in front.
- **Names in Hebrew, Arabic, Thai or the scripts of India show as boxes.** The page draws
  with the two fonts it brings (Latin, Cyrillic, Greek, and a few signs), and the browser's
  own are let in for emoji and for Chinese, Japanese and Korean only.

## Which browsers

The window is drawn with WebGPU where the browser has it, else with WebGL 2. Tried, without
a window of their own (the builds Playwright brings, on macOS, 2026-12-16): Chromium 159,
Firefox 159 and WebKit 27.2: signing in, home, playing as it is and converted, the lists,
full screen, a (pretend) controller, another client's remote control, signing in with a
code. Chrome itself was tried by hand with the spike before
(docs/spike). Safari and Firefox themselves, and any phone, were not: `docs/qa-checklist.md`.

## Trying it

```sh
node web/smoke.mjs                      # --engine=firefox or webkit for the others
```

serves `target/web` on a port of its own, signs in to the test server of `CLAUDE.md`
(`BLITFIN_TEST_SERVER`, `BLITFIN_TEST_USER` and `BLITFIN_TEST_PASSWORD` say another), opens a
library, plays an episode the server converts and looks whether its time moves. It marks
that episode as played that far.

```sh
node web/together.mjs                   # --shots=<folder> for pictures, --trace
```

signs two users of that server in to two browsers and has them watch together
(docs/decisions/0071): one starts a group, the other joins, and after each thing either
does it says how far apart the two play, failing beyond half a second; one puts a second
film after what plays (`--added=<what to search for>`, something shorter than the first),
the order and the repeating are set from both lists about the group, and "next" brings
both to that film; one leaves the group from the player at the end, and plays on alone. The second user is
`BLITFIN_TEST_GUEST` with `BLITFIN_TEST_GUEST_PASSWORD`, or the test server's `guest`. It
also counts how often a page's subtitles said their lines changed: a page that keeps
placing them is too busy to keep time.

`web/look.mjs` is for looking: it does the steps it is given (keys, text, clicks, a pretend
controller's buttons, something to run in the page) and saves pictures of the page. It
says at the end what the video, the server's socket, the page's storage and its hold on the
display were. Its head says how, and how to put another name into what the server answers,
to see one drawn that the test server has not.

`node web/bench.mjs` measures the page beside the web client the server itself hands out,
in the same browser: what a first visit fetches, how long until home is there, the memory
of the browser's processes, and the frames while a library is scrolled. It prints a table;
`docs/bench/` has what it said (2026-12-16: alike in time and frames, less memory in a
library, more to fetch).

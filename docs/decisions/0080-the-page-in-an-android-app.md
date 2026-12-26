# 0080: Blitfin's page in an Android app

Status: accepted (2026-12-26); the package builds and runs on the SDK's pretend devices,
a phone and one the size of a television: signing in, home, a search, playing, going
back. **It has not run on a real phone or television.** The owner asked "can we build an android apk with
what we have?", and to what was found: "device, both phone and tv, we can install jdk and
android sdk here".

## What there was

- GPUI as pinned draws on macOS, Linux, Windows, iOS and in a browser. It has no Android.
  Where it lives now there are proposals for one, none found to be taken in, and ports
  by others. The player for mpv puts its picture into a window of each system in a way of
  that system's (0017), and has none for Android.
- Blitfin as a page (0055), which GPUI's side for a browser already takes for possibly on
  Android: fingers, a fling that runs out as Android's does, its keyboards.
- `PRODUCT.md` said that no programs for phones were planned.

## Decided

- **The page, inside an app** that shows it in the system's WebView
  (`tools/package/android/`, made by `tools/package/android.sh` from `target/web`).
  Nothing of the screens is the app's: it is the same page, and Blitfin only. A program
  of Android's own would be GPUI for Android and mpv's picture on an Android surface:
  a port, for when GPUI has the first.
- **One app for phones and televisions**: it needs neither a screen to touch nor a
  television, is listed by both launchers, and has a banner for a television's.
- **With the SDK's own tools and no Gradle** (`aapt2`, `javac`, `d8`, `zipalign`,
  `apksigner`), one class, and no library but Android's. Gradle would fetch its plugins
  and theirs to do those five steps, and the script reads as the other packages' do.
- **What the app does, which a browser would have** (`Main.java`):
  - hands out the files from inside the package as `http://localhost/`: this machine's
    own name, so that the page counts as safe, and plain `http`, as a server at home
    is; `.wasm` as `application/wasm`;
  - keeps the whole screen, and turns with the device: the page has a narrow layout;
  - keeps Android's keyboard down until a field asks for it. The page has something to
    type into in hand at all times, for the keys, and Android put its keyboard up for
    that whenever the app came back from behind another.
- **Not `https` for the page's own address**, which was tried first, with the WebView
  told to let such a page ask a server over `http`. It did let it ask, and signing in
  and the pictures worked; but it played no video from that server ("format error",
  while the same file, fetched and played from memory, played). Under plain `http`
  nothing is mixed, and nothing has to be allowed.
- **Android's "back" is the page's `escape`.** Where there is nothing to go back from,
  the page says so and the app is left, as apps are: `platform::leave()`, called from
  home and from the form to sign in, calls `blitfinApp.leave()` where a page has such a
  thing. A page in a browser has none, and the desktop's programs do nothing there.
- **A remote's middle key is `enter`**, under which the page knows it.
- **The display stays on while something plays.** The page asks the browser for that
  (`crates/platform/src/wake.rs`); a WebView has nobody to grant it, so the app answers
  the same question itself (`page.js`), and the page is as it was.
- **What the page keeps is not backed up** by the system: the server's token is in it.
- **A package for trying**: signed with a key made where it is built, and open to a
  computer's browser to look into (`chrome://inspect`). It is in no release and on no
  store. A release wants a key that is kept, which is the owner's to make and to keep.
- `PRODUCT.md` says phones and televisions now, by this app.
- **`node web/look.mjs --touch`** is the page as a phone's browser has it, with `tap:`
  and `swipe:` for a finger. The browser itself is run at a phone's dots to a pixel: only
  told to say so, it gives the canvas a pixel to a dot and everything draws 2.6 times
  too big, which is the browser's pretending and not the page.

## Known to be missing

- **A remote with arrows, a middle key and "back" reaches the cards, a page, playing,
  pausing, seeking and the volume, and nothing else.** The player's lists, the list of
  more, the search and Settings are on letters or on a controller's other buttons
  (0035), which such a remote has not. That is to be designed, not mapped: what a
  television's apps do there is looked up first.
- A row of cards does not move under a finger drawn along it: its two arrows do.
- The player is the browser's (0055): what the device's WebView decodes plays as it is,
  the server converts the rest, and no sound is passed through.

## How it was checked

Without a window, the page built for trying, the test server beside it:

- Going back: from the form the app is told to leave; from a library it is not, and
  home shows; from home it is; with the list of more open it is not, and the list closes.
- The display: with `page.js` run in the page, an episode playing asks the app once to
  keep it on, and leaving the player lets go.
- A phone held wide (915 by 412) and tall (412 by 915): the form and home fit, both
  ways. A tap on a card opens its page, a tap on "Play" plays, a tap on the picture
  pauses, a finger drawn up scrolls home.
- A television (960 by 540), arrows and `enter` only: home, along and down its rows, a
  page.
- **On the SDK's emulator**, with no window (`-no-window`), Android 16 with WebView 133,
  the test server reached as `10.0.2.2`, the page asked through the WebView's door for a
  computer (the package being one for trying):
  - A phone (1080 by 2400): the app starts on the form; a touched field brings the
    keyboard and the page shrinks to above it; typed, signed in to a server on `http`,
    home shows with its pictures; "Play" plays (854 by 480, the time going on) and the
    window holds the display on, a touch pauses, "back" leaves the player and the hold
    is gone; a remote's arrows move the selection and its middle key opens; "back"
    from a page goes home, from home to the launcher, and the app started again is
    where it was, not loaded anew. Turned wide, the page is 915 by 412 with a canvas of
    2402, not loaded anew. The search sign brings the field and the keyboard, typing
    finds, "back" puts the keyboard away.
  - The size of a television (1920 by 1080, the page 960 by 540), keys only: the form
    filled in with arrows between its fields and sent with the middle key, home, down
    and along, a page, the middle key plays an episode the server converts, pauses it,
    `right` steps ten seconds, "back" leaves.
  - Drawn with WebGL 2: this WebView gives no WebGPU. Nothing on the console but that.
  - Android's own "Viewing full screen" comes up once at the first start, on a phone's
    system, and takes the first touch or key.
- The package: `tools/package/android.sh` made it at the first run, with a JDK 21,
  build-tools 36.1.0 and the platform of Android 16 (the SDK's licence accepted for the
  owner, at their word). 5.4 MB with the page as a release builds it, which passed
  `node web/smoke.mjs` first. It says of itself: `dev.jcquintas.blitfin`, 0.2.0, for
  Android 8 and later, the network and nothing else asked for, listed by a phone's
  launcher and a television's, a screen to touch not needed. Its signature holds.

**Not tried**: a real phone or television, and so a television's own system: its
launcher with the banner, its keyboard for a remote. Sound (the pretend devices ran
without). A game controller. Watching together and another client's remote control,
which need the server's socket: it was asked for and nothing was refused, no more is
known. WebGPU, on a device whose WebView has it.

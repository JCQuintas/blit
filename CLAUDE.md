# Blitfin

Jellyfin client on GPUI (desktop + web).

- `PLAN.md` is the authoritative implementation plan. Read it fully before writing code.
- Decisions and deviations live in `docs/decisions/NNNN-title.md` (ADRs). Read them too: they override the plan where they say so.
- `PRODUCT.md` says who the programs are for, what they are and what they are not, for work
  on the screens (the Impeccable skill reads it). It describes no look.
- `DESIGN.md` says the look as the programs draw it: the colours by their names, the type,
  the lengths, the parts and what not to do with them. Change it with what it describes.
- Spike reports live in `docs/spike/`. `docs/linux-runs.md` says what was run on Linux and
  when, `docs/windows-runs.md` the same of Windows; `docs/qa-checklist.md` what a person still has to try by hand; `docs/building.md`
  what a machine needs to build and run it; `docs/bench/` what was measured, and where.

## Layout

- `crates/`: the product workspace (root `Cargo.toml`). Before every commit, from the repository root:
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and
  `cargo clippy --target wasm32-unknown-unknown -- -D warnings`: all of it but the player
  for mpv is for a browser too.
- `web/`: Blitfin as a page (docs/decisions/0055, `docs/web.md`). `web/build.sh` builds it into
  `target/web` (`dev` after it: quick, not optimized), `node web/smoke.mjs` signs in to the test
  server from a browser without a window and plays (`--engine=firefox`, `webkit`), and
  `node web/look.mjs <folder for pictures> [steps]` does what it is told there and saves
  pictures of the page: `key:`, `type:`, `click:`, `down:` and `up:` (the pointer held, to
  drag), `pad:` and the rest are in its head
  (`--size=760x600` for a narrow one; `--touch --size=915x412` for a phone's browser,
  `--touch --size=412x915` for one held upright, docs/decisions/0086, with
  `tap:` and `swipe:` for a finger).
  `node web/together.mjs` signs two users in to two such browsers and has them watch
  together (docs/decisions/0071; `--trace` says where each is while it waits).
  `node web/bench.mjs` measures the page beside the server's own web client and prints a
  table for `docs/bench/`. The page takes in its address what the program takes on its
  command line (`?item=S02E02`).
- `spikes/` and `spikes/web/`: Step 0 throwaway code, each its own workspace with its own lockfile.
- `tools/codegen`: regenerates `crates/jellyfin-api` from the checked-in OpenAPI spec
  (`cargo run --manifest-path tools/codegen/Cargo.toml`). Its own workspace too.
- `tools/package/macos.py`: makes `Blit.app` and `Blitfin.app` and a disk image of each
  under `target/package/`, libmpv inside (docs/decisions/0052). `--debug` takes the debug
  build, `--only blit` or `--only blitfin` makes one.
- `tools/package/icons/`: each program's icon, the drawing (`.svg`) and a picture of it
  of 1024 by 1024 (`.png`), which the packages and the page take theirs from
  (docs/decisions/0059), and the same for Windows (`.ico`), which `ico.py` there makes
  from the picture on a Mac and each program's `build.rs` puts into the program's file.
  Change all three together.
- `tools/package/flatpak.sh blit|blitfin`: makes a Flatpak of one, a file to install under
  `target/package/`, libmpv inside, from the manifests in `tools/package/flatpak/`
  (docs/decisions/0056; Linux, with `flatpak-builder`). `rust.yml` there names the Rust it
  builds with: change it together with `rust-toolchain.toml`.
- `tools/package/windows.ps1 -Mpv <folder>`: on Windows, makes a folder and a zip of each
  program under `target\package\`, libmpv inside, from the folder mpv's own libmpv for
  Windows was unpacked into (docs/decisions/0060; `-Only blit`, `-DebugBuild`).
- `tools/package/web/`: Blitfin's page as a container image, the files of `target/web` on
  nginx (docs/decisions/0079; `Dockerfile`, `nginx.conf`, and `.dockerignore` at the root,
  which says what a builder is sent). After `web/build.sh`, from the root:
  `podman build -f tools/package/web/Dockerfile -t blitfin .` A release sends it to
  `ghcr.io/jcquintas/blitfin` (the job `image` of the release workflow).
- `tools/package/android.sh`: Blitfin's page as an Android package, for phones and
  televisions (docs/decisions/0080): `target/web` inside an app that shows it in the
  system's WebView (`tools/package/android/`: the manifest, `Main.java`, `page.js`,
  which the app runs in the page, and `icon.py`, which makes its icon from the
  drawing). With a JDK (`JAVA_HOME`), Python 3 and the SDK's own tools, no
  Gradle; `docs/building.md` says what to install. A release has it (`--release`, the job
  `android` of the release workflow), signed with the key that is among the
  repository's secrets (docs/decisions/0082). There a remote's middle
  key on a field brings the system's keyboard (docs/decisions/0081). It is tried on
  the SDK's emulator with `-no-window` (no window here, then), steered with `adb shell
  input` and looked at with `adb exec-out screencap -p`; the test server is
  `http://10.0.2.2:8096` from in there.
- `tools/package/ios.sh`: Blitfin's page as an iOS app, for iPhone and iPad
  (docs/decisions/0083): `target/web` inside an app that shows it in the system's
  WKWebView (`tools/package/ios/`: `Main.swift`, `Info.plist`, `icon.swift`, which makes
  its icon from the drawing, and `Blitfin.xcodeproj`, written by hand, which the script
  builds with `xcodebuild`). The app it makes is for
  Xcode's simulator; `--device` makes one for an iPhone or iPad, signed by the team
  `IOS_TEAM` names or by nobody, and a file of it, `target/package/Blitfin-<version>.ipa`.
  A release has that file signed by nobody (docs/decisions/0084; the job `ios` of the
  release workflow), for a tool that signs it with the account of whoever installs it.
  The app is tried in the simulator with no window: `simctl boot`, `install`,
  `launch`, `io <device> screenshot`, on a device made for the trial (`simctl create`)
  and deleted after it, and never `open -a Simulator`. Nothing there can be touched from
  a command line, so the app for the simulator runs in the page what `tmp/ask.js` in
  its own data folder says and writes the answer to `tmp/answer.txt` (`Trial` in
  `Main.swift` says the rest). Where a finger is the pointer the page takes what is
  typed as `input` events on its `textarea`, and enter as a `beforeinput` of
  `insertLineBreak`, not as key presses. The test server is `http://127.0.0.1:8096`
  from in there.
- `.changeset/`, `package.json`, `tools/release/version.mjs`, `.github/workflows/release.yml`:
  how a release is made (docs/decisions/0061). A change that somebody using the programs
  would notice comes with a file in `.changeset/` (`npx changeset` after `npm ci`, or by
  hand: `.changeset/README.md`), which says it in one short line: what it brings, not
  how, nor every part of it. The version is `package.json`'s, raised by the pull request
  the workflow opens; `node tools/release/version.mjs` writes it into `Cargo.toml` and
  `Cargo.lock` (`--check` says whether they agree), so it is not edited there by hand.
  Merging that pull request releases: pull `main` afterwards.
- `tools/bench/bench.py`: measures both programs (memory, processor, start, frames) in
  scripted runs of the release builds and writes a table under `docs/bench/`
  (docs/decisions/0054; `--help` has its options). The screen has to be unlocked.
  `tools/bench/make-media.sh` makes the AV1 file it plays, into `target/bench/`.
- Run cargo from inside the repository: `rustup` picks the toolchain from the working directory.

## Run

- libmpv has to be installed (`brew install mpv`; `libmpv-dev` on Debian and Ubuntu), and on
  Linux libudev to build (`libudev-dev`), for game controllers.
- Two programs (docs/decisions/0016). Blit, the player: `cargo run -p blit -- <file or address>`.
  Given nothing, it shows its mark, "Play a video", a line that says how, and a button: a
  file dropped on the window plays, and "Open…" (`enter`, or `cmd-o` from anywhere,
  `ctrl-o` off macOS) asks for one in the system's own dialog (docs/decisions/0067). A
  scripted run then says `screen=welcome` and shows no dialog: `asked=true` once it was
  asked for, and `BLIT_PICK=<file>` is what would have been picked. Given a folder, or to somebody at a controller (`pad:accept`
  there), it lists what there is to play, to pick from (docs/decisions/0053; its keys are
  in `crates/blit/src/files.rs`, and a scripted run then says `screen=files`). What plays
  to its end stays, on its last picture. From either of those two screens `cmd-,`
  (`ctrl-,` off macOS, `pad:start`, the sign at the top right, "Settings…" in a Mac's
  menu bar) shows Blit's Settings, the screen Blitfin has (below) with two sections,
  "Subtitles" and "General" (docs/decisions/0077), and a run says `screen=settings`.
  Blitfin, the Jellyfin client: `cargo run -p blitfin` shows a form to sign in the first
  time, by name and password or by a code that somebody signed in lets in (the code's
  screen is there while the code is asked for, and a run says `code=asked`), and goes back
  to that server afterwards (docs/decisions/0019, 0028, 0038). "Switch user" at home
  (`ctrl-shift-s`) goes to the form without signing out, and the form offers who signed in
  before, to go back to without a password (docs/decisions/0040). It also offers the servers
  that answer on the local network (docs/decisions/0039); a `--check` run asks nobody unless
  `BLITFIN_DISCOVER=<address>:<port>` says whom, and `spikes/fixtures/discovery_answer.py`
  answers there as servers do. For scripts,
  `-- --server <address> --user <name>` with the password in `BLITFIN_PASSWORD` does without
  the form. It shows what the server has to pick from; `--item <part of a name>`
  plays that at once (docs/decisions/0021, 0023, 0026, 0029, 0031, 0034). Video output exists for macOS and Linux (on X11 the picture covers the
  controls; docs/decisions/0017).
- **An agent's own tests open no window on the machine somebody works at.** A scripted run
  (`--check`, below) opens one, which takes the keyboard from whoever is typing and gets
  their keys itself; so do a browser with `--headed` and `tools/bench/bench.py`. What is
  tried without one: `cargo test`; Blitfin's screens as a page in a browser that has no
  window (`web/build.sh dev`, `target/web` served on `127.0.0.1`, then `node web/look.mjs`
  and `node web/smoke.mjs`); and the programs
  themselves on a Linux machine in a container with a display of its own
  (`docs/linux-runs.md`). A window here only when the owner asks to see the program.
- For either, `--check 5 --shot out.png` runs for five seconds without sound, prints what
  happened, saves a picture of the window, and exits with 0 only if the picture moved (or, for
  Blitfin's grid, if it has items). On macOS a window that another one covers whole is not
  drawn, and its picture is of what it showed last. It also says how big the window ended
  up, and whether above the others (`t` in the player, macOS only; docs/decisions/0050).
  `BLIT_WINDOW=1920x1080` opens either program's window that size instead of 960 by 540:
  a television's with `k-sizes` at `3`, or a narrow one.
  What played says `dropped=` and `delayed=`, mpv's count of frames left out and shown
  late. `--frames` with it draws the window anew for every frame of the display from
  halfway on and says how far apart those came (`late=` is how many a frame or more behind;
  one in six on the Mac's 120 Hz display whatever is drawn, docs/decisions/0054).
- `--keys "space right"` with `--check` presses those keys halfway through; `wait:<seconds>`,
  `type:<text>`, `point:<x>,<y>` (moves the pointer there; a negative number counts from the
  right or the bottom, and the seek bar is at `-78`), `click:<x>,<y>` (clicks there), `pad:<button>` (a press on a game
  controller: `accept`, `back`, `start`, `lb` and the rest of `Button::name` in
  `crates/app/src/pad.rs`), `hold:<path>` and `drop:<path>` (a file held over the middle
  of the window as one dragged from another program is, and let go of there; no spaces in
  the path), `close` (on a Mac the system's own closing, as the red button does it) and
  `quit` can stand among them.
  The player's keys are in `crates/app/src/keys.rs`
  (docs/decisions/0018, 0032; `[` and `]` for slower and faster, and `shift-q` for the
  list of options: docs/decisions/0063). `tab` puts the keys on the bar's buttons
  (docs/decisions/0081): `left` and `right` along it, `enter` presses the one they are
  on, `up`, `tab` or `escape` is the picture again, and a run says `bar=<button>`.
  In the app on a phone the bar ends in "Turn sideways" (`bar=turn`), which stands the
  screen on its side whatever the phone's own turning is set to, until it is pressed
  again or the player ends (docs/decisions/0085; `platform::turns`, `platform::turn`).
  Where a finger is the pointer a touch on the picture brings the controls and puts
  them away, and only the bar's sign pauses (docs/decisions/0088).
  Inside the app for Android `up` and `down` do what `tab` does and are not the volume
  (`platform::own_volume`): a remote has nothing else. Its lists (`shift-a` audio, `shift-s`
  subtitles, `shift-q` options) are panels over the controls' right end
  (docs/decisions/0078): a track is named by its language, with the rest small under
  it (a number for a title is left out, and two that read the same are counted:
  "English 2"). A list of tracks has only the tracks; everything to set is in the
  options, where a row with an arrow at its end leads to a list of its own, from which
  `escape` goes back: "Quality" (where the source has any), "Speed", "Subtitle
  appearance" (their size and how they look; `shift-q down enter` in Blit), then the
  switches "Pass sound through to a receiver" and "Picture in picture" (`t`, the
  window small above the others), and "Keyboard shortcuts" (not where there are no
  keys, `platform::keyboard`: in the apps and a phone's browser, docs/decisions/0085;
  the list of more leaves it out there too, and is a row shorter). A run
  says `list=` with the row the keys are on. The
  grid's keys are in `crates/blitfin/src/browse.rs`. `up` from its first row is on the
  bar along the top (docs/decisions/0081; a run says `bar=home`, `bar=library-<n>`,
  `bar=search`, `bar=more`): `left` and `right` along it, `enter` as a click, `down` or
  `escape` back to the cards. In a narrow window, a phone held upright, the bar is along
  the bottom instead (docs/decisions/0087): "Home", "Libraries" (the way to a list of
  them, `bar=libraries`), "Search" and "More", come to by `up` from the first row and by
  `down` past the last, and left by either. A library's head has "Filter" and "Sort"
  as signs there (docs/decisions/0088). On an item's page `left` and `right` go along its buttons
  from its own card (`button=Watched`). There `m` opens
  the list of more (under the face at the top right, which is what to click for it), and `ctrl-shift-o` asks before it signs out, as `w` does on a series
  before it marks all of it: `down enter` after either (docs/decisions/0057). The list of
  more has "Settings" fourth from its end (`m end up up up enter`, or `cmd-,` from
  anywhere at the grid, `ctrl-,` off macOS): everything there is to set, on a screen of
  its own (docs/decisions/0073, 0077; the screen is `crates/app/src/settings.rs`, both
  programs', and `crates/blitfin/src/settings.rs` Blitfin's rows). Its rows are in three
  sections named along the top, one shown at a time: `tab` and `shift-tab` go from
  section to section and round (`pad:rb`, `pad:lb`), and `up` from a section's first row
  is on the names, where `left` and `right` do. In a narrow window the names are a bar
  along the bottom, a sign over each (docs/decisions/0087), and `down` past a section's
  last row is on them as well. `up` and `down` go from
  row to row there, `left` and `right` set the row one back or one on, `enter` flips a
  switch and on a row of several lists them all, as a click does (`up`, `down`, `enter`
  to pick, `escape` to put the list away; a run then says `choosing="<name>"` too),
  `pad:accept` sets a row to its next and round with no list, `escape` goes back, and a
  scripted run says `screen=settings
  section="<name>" setting="<row>" set="<how>"`. "Playback": "Video quality" (by the size of
  the picture: "Original", "4K", "1080p", "720p", "480p"; docs/decisions/0075), "Skip
  intros and credits", "Play the next episode", "Jump back and forward", and outside a
  browser "Pass surround sound through". "Subtitles": "Size", "Colour", "Opacity",
  "Weight", "Edge", "Edge colour", "Background" and "Position", with a line of them beside the rows, on
  a picture of the user's own (docs/decisions/0076). "General": "Size of everything" (six
  steps, docs/decisions/0058) and "Clear what is kept". A new setting is a row there, not
  a row of the list of more. The
  form to sign in has the size as `cmd--` and `cmd-=` (`ctrl` off macOS), and `cmd-e`
  there shows the password; `down` from its last field goes on to its two buttons
  (`button=submit`, `button=with-code`), which `enter` presses. `enter` in a field goes
  on to the next empty one, and signs in from the last.
  "Watch together" is the row before "Settings" (`m end up up up up
  enter`; docs/decisions/0071): the server's groups to join, after "Start a group". In a
  group it lists what to do about it ("Stay in the group", "Watch what the group plays"
  for who left its player, "Leave the group"), as the sign beside the face does, and a
  run says `together="<name>" members=<n>`. What somebody in a group picks plays for all
  of it, each in a player that does what the group says: leaving that player (`escape`)
  leaves the group playing. While the group plays something, the list of more has "Play
  next" and "Play last" for the card the selection is on, after "Play from the start" (on
  a movie's page `m down down enter` puts it after what plays, which plays on), and the
  lists about the group have "Shuffle" and "Repeat" before the row to leave. The player
  has the sign too, at its top right, and
  `shift-g` there lists "Stay in the group", those two, and "Leave the group" (`shift-g
  down down down enter` leaves, and plays on alone; a controller gets to it by "Watching
  together" in the options). A group's members are users, so trying it takes two of them
  (`guest` is the second); `node web/together.mjs` does, in two browsers without windows,
  and says how far apart the two play, and `BLITFIN_TEST_SERVER=http://127.0.0.1:8096
  cargo test -p blitfin --test together` does with two of mpv itself, playing into
  nothing.
  In a library the list has "Filter" and "Sort" third and fourth (`m down down enter`):
  "Filter" lists what narrows the library, each row the way to its list, the first row
  taking all of it away (docs/decisions/0067).
  `?` shows what the keys do where the user is, and puts that away again.
  The form's fields and the search's are `app::field` (docs/decisions/0064): `left`,
  `right`, `home` and `end` move the caret in them, so in a search (`/`) they go over the
  cards only after `down` or `enter` took the keys out of the field (`up` from the first
  row puts them back, and a run says `keys=field` while they are in it). What a search
  found stands a kind to a row ("Movies", "Shows", "Episodes"), the first 24 of each. Home's
  sections, and an item's page's, are rows that go sideways: one `down` from each to the
  next, `left` and `right` along one and no further (docs/decisions/0068). `enter` on a
  card opens the item's page, and `enter` there plays it; a card plays at once only where
  its row is about going on: home's "Continue watching" and "Next up", a season's
  episodes on its page, and in a playlist (docs/decisions/0070; `shift-enter` plays a
  card from its start wherever it is). A series' page
  has its seasons as the first of those rows, a season's its episodes (in a narrow
  window a list downward, as a narrow grid of wide pictures is, a playlist's:
  docs/decisions/0089; `down` goes a row at a time there and `left` and `right` nowhere),
  and `enter` on the page's own card plays the episode that comes next. One more `down`
  from a page's last row brings its foot into view ("About": who made it, what its file
  holds). `end` is
  the last card there, the server's folder for playlists (left out while nothing is in it,
  which on the test server something is), so `end left enter` opens the last
  library ("Stacks" on the test server) and `end left left left enter` the first, Movies;
  the server's folder for collections comes before that one (docs/decisions/0037).
- `BLIT_LOG=info` or `BLITFIN_LOG=info` makes a program say more on standard error (default
  `warn`), including what mpv itself reports, such as the decoder it picked. `debug` adds a
  great deal from the graphics stack. Blitfin's settings live under the identifier `dev.jcquintas.blitfin`;
  `BLITFIN_CONFIG_DIR` moves them, `BLITFIN_CACHE_DIR` its cached pictures and what it
  keeps of the server's answers (`answers/`, a folder to a user; docs/decisions/0072): home,
  a library's first page and an item's page show from there at once while the server is
  asked again, so a scripted run that looks at what shows first has a `BLITFIN_CACHE_DIR`
  of its own. What the selection or the pointer rests on for half a second is asked for
  ahead, and the server's word of a change asks again for what is shown. Among the settings is
  what was picked for each series, its audio and its subtitles (`k-series-tracks`,
  docs/decisions/0041): remove it before a scripted run that looks at which tracks are on.
  The server too goes back to the subtitles an item was last played with, and marking the
  item unwatched does not end that: a run that leaves subtitles on S02E02 makes the live
  test of its audio fail (the server converts, to draw them) until the episode is played
  once more with none. `python3 spikes/fixtures/reset_marks.py` does that, and takes away
  the watched marks that runs which play leave, which the live tests fail on too.
  `k-library-order`, `k-library-shown` and `k-library-narrowed` are how libraries were last
  shown: the order, which items, and each library's genre and year
  (docs/decisions/0034). Remove them before a scripted run that counts what a library has.
  `k-audio-passthrough` is `1` where surround sound is handed to the audio device undecoded
  (docs/decisions/0045; the switch is a row of the player's options, "Pass sound
  through to a receiver", and a
  scripted run says `passed=true` when it happens, which takes a file with such sound).
  `k-sizes` is the step everything is drawn at, 0 to 5, and after a space the subtitles'
  own if they have one (docs/decisions/0058; theirs is the first row of "Subtitle
  appearance", from the player's options). Nothing is drawn bigger than the window has room for, so a step
  shows in a big window, and in one under `app::size::NARROW` wide, where the steps go
  up to the width over 300 (docs/decisions/0089): remove it before a scripted run that
  compares pictures.
  `k-subtitles` is how subtitles look, seven words: the colour, what is around the
  letters, what is behind them, their weight, how much of them there is, how high
  they stand and the colour of what is around them (docs/decisions/0069, 0076, 0077; the
  seven rows after the size there, "Colour", "Opacity", "Weight", "Edge", "Edge colour",
  "Background" and "Position", each going on to the next when picked).
  `k-sound` is how loud things play, in hundredths (docs/decisions/0062). Blit keeps that
  too, how subtitles look and `k-sizes`, and nothing else: under `dev.jcquintas.blit`, or where `BLIT_CONFIG_DIR` says. A
  scripted run plays at full volume and neither takes nor keeps it; in the player a wheel
  turns the volume, and the pointer goes away with the controls, which only a run by hand
  shows.
  `k-skip-segments` is `1` where intros, credits and the like are skipped unasked
  (docs/decisions/0046). The test server knows of none, which takes a plugin:
  `spikes/fixtures/segments_proxy.py <port> <seconds> <server> Intro:2-8 Outro:15-20`
  stands before it and answers that for it, and Blitfin signs in to the stand-in's address.
  `k-max-bitrate` is the quality limit kept, in bits a second: one below what a file takes
  makes the server convert it (`100000` does for the second season's episodes;
  docs/decisions/0042). A quality is named by the size of its picture, and one of those
  (`QUALITIES` in `crates/blitfin/src/server.rs`) limits how wide the picture is as well
  (docs/decisions/0075); any other number of bits is named by them and limits them only.
  `k-wait-at-end` is `1` where what plays stays at its end and what follows waits to be
  asked for ("Play the next episode" off), and `k-step-seconds` how far a step back or
  forward goes in what plays, 5, 10, 15 or 30 (docs/decisions/0073). Remove both before a
  scripted run that plays on into the next episode or counts on steps of ten seconds.
- While something plays, either program is among what plays on the system (Now Playing,
  MPRIS) and takes its media keys (docs/decisions/0048). A scripted run is not, unless
  `BLIT_MEDIA_CONTROLS=1` asks, and then says `listed=true`: the keys of the machine it
  runs on would go to the run.
- Blitfin keeps access tokens in the system's keychain. For scripted runs, and on machines
  without one, set `BLITFIN_SECRETS=file` together with a `BLITFIN_CONFIG_DIR` of the run's own:
  the tokens then go to plain files there, and nobody's real keychain is touched.
  `BLITFIN_SLOW_PICTURES=<milliseconds>` holds every picture back, to see what shows meanwhile.
- Every screen, list and action has to be reachable with a game controller as well as with
  the keyboard and the pointer (docs/decisions/0035): bind its buttons where the keys are bound,
  and try it with `pad:` steps. `BLIT_PAD_ACCEPT=east` or `=south` says which of the two lower
  buttons accepts. `cargo run -p app --example pads` prints what the buttons of the
  controllers plugged in are taken for, without a window.
- What differs in a browser goes behind what is there for it, not into the screens:
  `crates/player-html` (the player), `crates/blitfin/src/network.rs` (what runs requests) and
  `kept.rs` (where things are kept), `crates/platform`, and `crates/app/src/picture.rs`.
  A browser's own way back goes back in Blitfin (docs/decisions/0089): each screen says
  how many steps in it is (`depth`), `Root::depth` adds them up, and
  `platform::back` keeps the browser's history as deep. A new place to go back from
  is counted there. A
  browser's player picks no tracks inside a file (`PlayerCapabilities::picks_no_tracks`):
  other audio and subtitles that are pictures come by asking the server again. `std`'s clock
  panics there: `web_time::Instant`.
- Windows builds and runs in a virtual machine, and its package is a zip (docs/decisions/0005,
  0060; `docs/windows-runs.md` says what was run there and how). On another system, what
  is written for it is checked without linking: `cargo clippy --target
  x86_64-pc-windows-msvc -p blit -p platform --all-targets -- -D warnings` (Blitfin does
  not check that way). A test must not take a path to begin with `/` or a home to be
  where things are kept: Windows has neither.
- Blit must never depend on the `jellyfin` crate, directly or through `crates/app`:
  `cargo tree -p blit -e normal | grep -i jellyfin` has to print nothing. CI checks it.
- `BLITFIN_TEST_SERVER=http://127.0.0.1:8096 cargo test -p jellyfin --test live` runs the Jellyfin
  client against the disposable server from `spikes/fixtures`. Its media, posters, subtitle
  files, a second season with two languages of audio and subtitles inside, what is said
  about them (`.nfo` files), and a library of 120 small movies ("Stacks") for grids to scroll
  included, come from
  `spikes/fixtures/make-media.sh`. The last episode of that season also has subtitles that
  are pictures (`spikes/fixtures/make_pgs.py`, docs/decisions/0049): French ones as a
  Blu-ray disc has them, which come as a file beside a conversion, and German ones as a
  DVD has them, which the server can only draw into a conversion's picture.
  `spikes/fixtures/jellyfin_setup.py` makes the server pick up what was added, make the
  small pictures a seek bar shows (docs/decisions/0033), puts together a playlist
  ("Spike Mix") and a collection ("Spike Pair"), and makes a second user, `guest`.
- How the programs look is drawn as a page first, in `design/` (docs/decisions/0068;
  `python3 -m http.server` there shows it, every screen of both programs with made-up
  names and pictures), and the screens are put together from the parts that page has:
  `app::parts` (`crates/app/src/parts.rs`: the mark and the wordmark, buttons, the white
  line around what is selected, panels and their rows, what darkens a picture under
  words, a face for a name) and `app::Icon` for a sign (`crates/app/icons/`), not a
  character. The brand's colour (`theme::VOLT`) is for the mark, for progress and for
  what is on; what is selected, and the one button a screen is about, are white.
  Everything is written in Archivo (`theme::FONT`; its files are in `crates/app/fonts/`
  and are built in), a name in capitals by `parts::title` in its narrow cut. The narrow
  and the wide cut are families of their own there ("Archivo Titles", "Archivo
  Wordmark"), or Windows does not find them: `python3 crates/app/fonts/name_cuts.py`
  after putting in other files of them. What is
  drawn outside a program's top view (a tip under the pointer) says its font itself.
- A screen writes out no colour: they have names in `crates/app/src/theme.rs`. Nor a
  length in pixels: `app::size::sized(points)`, which grows with the size picked, and
  arithmetic on the window's size divides it by `app::size::times` first
  (docs/decisions/0058). A line one pixel thin is the exception. Nor how far from the
  window's sides it begins: `app::size::edge(width)`, less in a window under
  `app::size::NARROW` wide, a phone held upright (docs/decisions/0086). What the keys
  or a controller's buttons do on a screen is said by `legend::line` (`crates/app/src/legend.rs`),
  and whatever a key does there has something to click as well (docs/decisions/0057).
  That line is there for somebody at a controller, and for somebody at the keys only once
  they ask (`legend::KEY`, which a screen binds in its own context): nothing that says
  what to press stands on a screen unasked, a key's name is not written on a button
  (`legend::press` is a controller's, while one is in use), and nothing over a picture
  says that it plays (docs/decisions/0067). Before a screen is made or made over, what
  the programs people know do there is looked up, and the system's own is taken where it
  has one: its dialog for a file, its menu bar (`app::menu_bar`).
  What is typed is typed into `app::field::TextField` (`crates/app/src/field.rs`,
  docs/decisions/0064), which has the caret, the selection, the clipboard and the pointer
  of a place to type: a screen does not gather text from key presses. What can be clicked
  has `cursor_pointer` and answers the pointer: `hover`, and `active` for while it is
  pressed (docs/decisions/0065). What the keys can be on takes the selection when the
  pointer comes over it (`on_hover`), without bringing anything into view: one thing is
  lit, not two (docs/decisions/0074). Not under a finger, where nothing is selected
  (docs/decisions/0087): a screen asks `parts::selecting(window)` at the top of its
  `render`, which the white line and a lit row go by, and again in each `on_hover`
  before it takes the selection. A phone's own way back comes as `escape` and brings no
  selection (`parts::watch_back`, docs/decisions/0088). A round sign (`parts::sign`) is
  never under a button's size to a finger: what stands beside one asks
  `parts::sign_room`. What scrolls has `app::scrollbar` beside it.
- Logging goes through the `log` crate. Never log an address with its query or a header: both
  can carry an access token.

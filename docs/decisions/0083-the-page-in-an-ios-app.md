# 0083: Blitfin's page in an iOS app, for iPhone and iPad

Status: accepted (2026-12-26). The app builds and runs in Xcode's simulator, on an iPhone
and an iPad of iOS 26.3, started with no window and steered through the page: signing in,
home, playing a file and a conversion, going back, held upright and on its side. **It has
run on no real device, and no finger has touched it**, the keyboard included. Asked for
with "then work on ios probably?", and to what was proposed: "Start iOS and use the
simulator". Since 2026-12-27 it is built from a project of Xcode's, for a device too
(below: "A project after all"), and a release has it as a file nobody signed (0084).

## Which way

GPUI as pinned has a side for iOS (`gpui_ios`: UIKit, Metal, touches, the keyboard). A
program of iOS's own on it would need a player of its own under GPUI's picture, mpv built
for iOS or the system's, which is what 0017 was for the desktop, done again. The page
already plays in a browser's player (0055), and iOS's reads the server's conversions
itself. So as on Android (0080): **the page, inside an app** that shows it in the
system's WKWebView. Nothing of the screens is the app's.

## Decided

- **One file of Swift** (`tools/package/ios/Main.swift`, `Info.plist`), made into the
  app by `tools/package/ios.sh`. At first with Xcode's compiler and no project, as the
  package for Android is made with the SDK's tools and no Gradle; now from a project
  (below).
- **The files go by a scheme of the app's own**, `blitfin://localhost/`. A WKWebView is
  not handed `http://localhost` to answer for, as Android's is. A page under such a
  scheme counts as safe, and is still let ask a server over plain http, which a page
  under https is not: the server's answers, its pictures, its video and its socket all
  came (below).
- **A server at home is reached over plain http**, by its number or by a name, and the
  app says so (`NSAppTransportSecurity`: the network at home, and whatever the page
  asks for). The system asks whoever uses it whether the app may reach that network,
  with the line `NSLocalNetworkUsageDescription` has.
- **The page stands inside what the screen leaves**: its corners, the notch, the bar to
  go home. Around it is the page's own dark. Blitfin's screens know of no such margins
  yet; when they do, the picture can have the whole screen.
- **A finger drawn in from the left edge goes back**: the page's `escape`. An iPhone has
  no key for it, and that is where iOS's own apps have it. From home it does nothing:
  an app of iOS is not left by going back.
- **The display stays on while something plays**, by the `page.js` the app for Android
  has, answered here by the app's own hold on the display.
- **What plays plays in the page**, under the page's controls, and without a second
  touch.
- **What the page keeps is kept out of backups**, as on Android: the server's token is
  in it.
- **No line for the volume in the player, in either app**, and what plays plays at full
  volume there (`sound::picked`, where `platform::own_volume`): an iPhone takes no
  volume from a page at all, and both devices have keys for it. The sign that turns
  the sound off stays.
- Dark from the first moment, whatever the system is set to. Upright and on either
  side; an iPad any way up. iOS 16 and later. The version is `package.json`'s, the
  number beside it the one the package for Android has.
- **For trying it, in the simulator only** (`Trial` in `Main.swift`, compiled into no
  app for a device): the simulator is started, looked at and stopped from a command
  line, but nothing there can be touched from one, and a window is not opened on this
  machine for a test. So the app runs in the page what a file in its own folder says
  (`tmp/ask.js`, the body of a function) and writes what that answers beside it
  (`tmp/answer.txt`). `BLITFIN_QUERY` in its environment goes after the page's address,
  what the page complains of is kept in `tmp/page.log`, and `blitfinTrial.wide(true)`
  in the page turns the device on its side, which no command does.

## Known to be missing

- **An app on a device.** One is built (below), signed by nobody, and a release has
  it as a file (0084). Signed with an account of Apple's it goes onto a device: not
  tried.
- **The keyboard.** It comes for a finger's touch only, so it never came. How the form
  stands over it (0081: laid out in the part of the page that shows) is as GPUI's side
  for a browser is written for Safari, and unseen.
- The swipe from the edge itself: what it sends was sent, and leaves the player.
- Playing on with the screen off, the system's place for what plays, a picture in a
  corner over other apps, sending the picture to a television.
- A server by a name of the wider network over plain http: allowed, and not tried.
- Apple's box for a television, which this app is not for.

## How it was checked

In Xcode's simulator, booted with no window (`simctl boot`), on a device made for the
trial and deleted after it. An iPhone 17, iOS 26.3: the page is 402 by 778 at three
dots to a point, safe (`isSecureContext`), with WebGPU, and finds `blitfinApp`.

- The form shows inside the screen's margins. Typed as a keyboard on screen types (the
  page takes its `input` events, not key presses, where a finger is the pointer): the
  address of the test server, `http://127.0.0.1:8096`, enter, the name, enter, the
  password, enter. Home shows, with the server's pictures.
- A film's page, and it plays: 854 by 480, the file as it is, in the page, not muted,
  its subtitles changing. A touch sent to the picture pauses and brings the controls;
  `escape` leaves.
- With a low limit on quality, an episode: the server's conversion (`master.m3u8`),
  read by the system's own player and not by hls.js, 426 by 240.
- The display is held while it plays and let go after (`page.log`).
- Stopped and started again: still signed in, and `?item=` plays at once.
- A plain socket to the server gets to the network (and is refused there, for want of a
  token): the page being safe does not hold it back.
- On its side, 750 by 382 between the notch's margins: home's bar with the libraries'
  names, the player filling the height, its bar with the buttons of a wide window,
  no line for the volume and no button to fill the screen, which an iPhone's page has
  not. Turned upright again, the page follows.
- An iPad Pro of 11 inches: the form with the wall beside it.
- The icon is on the home screen.

No sound was heard: the simulator ran with nobody listening.

## A project after all (2026-12-27)

On the first day Xcode here had not finished its first launch (`sudo xcodebuild
-runFirstLaunch`, with the owner's password): `xcodebuild` built no project, `actool`
compiled no icons, and `xcrun simctl` stopped at a dialog that asks for an
administrator. So the script used the compiler alone. The owner finished it ("ran the
first launch"), and:

- **The app is built from a project**, `tools/package/ios/Blitfin.xcodeproj`, written by
  hand: one target, the one file of Swift, `Info.plist`, and by their places `target/web`,
  the `page.js` of the app for Android, and the icon. Signing an app for a device, and
  asking Apple for what that takes, is Xcode's to do and wants one; and one way to build
  is less to keep than two. `tools/package/ios.sh` builds it with `xcodebuild`, with no
  window.
- **The icon is a catalog** the script makes under `target/` around one picture, which
  Xcode cuts to the sizes. The picture is made from the icon's drawing by `icon.swift`
  (0059, "A phone's own": the tile from edge to edge, nothing see-through; the one
  picture with its margin stood in a white frame on the home screen). The project finds
  the catalog there, so the script runs once before the project is built from Xcode's
  window.
- **`tools/package/ios.sh --device` builds for an iPhone or iPad.** With `IOS_TEAM`, the
  team of an account Xcode is signed in to, Xcode signs it and asks Apple for what that
  takes. Without, it is signed by nobody, which shows that it builds. No team is
  written in the project: whoever picks one in Xcode's window keeps that out of a
  commit.
- What is only for trying the app (`Trial`) is in no app for a device: looked for in
  the program built for one, and not there.

Checked: the project builds for the simulator and for a device (arm64, signed by
nobody) with no warning. The simulator's app from it, on an iPhone 17 of iOS 26.3
with no window: the page starts safe with WebGPU, signs in to the test server, plays a
film (854 by 480), holds the display meanwhile, and its icon is on the home screen.
**Signing was not tried**, nor a device: both take the owner's account.

## A page whose process ended (2026-12-27)

Found while trying 0086: the app, put on the simulated iPhone anew and started, showed
its ground and nothing else, and stayed so until it was closed and started again. The
simulator's log said why: the process WebKit runs the page in had ended ("process
crashed and the client did not handle it, not reloading"), and a web view whose process
ended shows nothing until it is told to load again. The crash was in the system's own
engine (JavaScriptCore, as it filled a table of the page's WebAssembly; a check of a
pointer), three times within three seconds on one start, once on another, and then not:
nothing of the page's.

A device does the same far more often for another reason: iOS ends the page's process
of an app that is not in front when it wants the memory, and whoever comes back finds
an empty screen.

- **The app starts the page again** when it is told the process ended
  (`webViewWebContentProcessDidTerminate`): from its beginning, which is home for
  somebody signed in, since the page keeps that. What the page had asked of the app is
  let go first: the display kept on, the screen on its side (0085).
- **Five times within a minute and it is left alone**, as before: a page that fails
  every time is not started for ever.
- What played is not gone back to. The server knows where it stopped, and home has it
  under "Continue watching".

The Android app is not changed: a WebView whose process ends takes the app with it
unless the app says otherwise, and the app started again shows the page.

Checked on the simulated iPhone (iOS 26.3), the app put there anew each time: before,
the ground and nothing else, and no answer from the page; after, the page's process
ended three times and the fourth showed home, and on the next trial once and then home.
Not tried: the process ended by iOS for memory, which takes a device.

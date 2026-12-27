# 0084: The iOS app in a release, signed by nobody

Status: accepted (2026-12-27). **Release 0.3.0, of that day, is the first with the
file** (below: "The first release with it"). **Nobody has installed it.** The owner
asked "is there a free way to get a developer certificate from apple?", and to what
there is: "well, lets publish an unsigned ipa then".

## What there is

- An app runs on an iPhone only when signed for it. Apple's programme for developers,
  paid by the year, signs for anybody's device, for TestFlight and for the store. It is
  not taken.
- An account of Apple's that costs nothing signs too, for the devices of whoever has the
  account and for seven days at a time. Nothing signed that way can be handed on.
- Tools that install an app from a file sign it first with the account of whoever
  installs it (AltStore, SideStore, Sideloadly), and sign it anew as the seven days
  run out. They take a file that nobody signed. Programs with their source in the open
  are handed out that way.

## Decided

- **A release has `Blitfin-<version>.ipa`, signed by nobody**: the app 0083 describes,
  built for a device. `tools/package/ios.sh --device` makes it, and the job `ios` of the
  release workflow runs that on a Mac after the page is built.
- **No key and no account of Apple's is among the repository's secrets**: there is
  nothing to keep and nothing to lose. Unlike the package for Android (0082), which
  installs only as signed by a key that is kept.
- The job held no release back while no runner had run it (`continue-on-error`), as
  the one for Android. One has (below), and that is out.
- What installs it and how is not this repository's to say beyond one line (`README.md`):
  those tools change, and say it themselves.

## The first release with it

0.3.0 (2026-12-27). The job `ios` ran on a runner for the first time (`macos-15`, an
older Xcode than the one the project was written with), in 103 seconds, with no
warning, and the release has `Blitfin-0.3.0.ipa`, 5.5 MB.

## Known to be missing

- The file on a device: untried, with any of those tools.
- TestFlight and the store, which take the paid programme and Apple's review. (The
  icon they ask for, with nothing see-through in it, is there since 2026-12-27: 0059.)

## How it was checked

`tools/package/ios.sh --device` here, with Xcode 27.2: no warning; the file is the app
in a folder `Payload`, zipped, 5.5 MB, for arm64, iOS 16 and later, with no signature
in it and nothing of what is only for trying the app in the simulator. `actionlint` on
the workflow.

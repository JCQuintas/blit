# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

People who run their own Jellyfin server and watch what is on it. Two situations count
equally, and neither follows the other (confirmed 2026-12-21):

- On a couch, a television across the room, a game controller in hand.
- At a desk, a window on a computer, keyboard and pointer.

Blit alone is also for whoever has a file, a folder or an address to play and no server to
sign in to.

## Product Purpose

Two programs. **Blit** plays a file, a folder or an address. **Blitfin** is a Jellyfin
client: sign in to a server, find what it has, play it, and keep the server told of what
was watched and where it was left.

Success, as `PLAN.md` §1 sets it: measurably lighter than the official Jellyfin Desktop
(memory, time to start, processor at rest, scrolling a big library), with playback at least
as good, from one codebase for desktop and for a browser. Not shown yet against Jellyfin
Desktop: see Evidence on Hand.

## Positioning

Two programs on one core (confirmed 2026-12-21). Blit is a plain player that knows nothing
of any server. Blitfin is the Jellyfin client built on that same player and on the same
parts of screens. The line between them is kept by the build: Blit never depends on the
Jellyfin code.

## Operating Context

- A person's own Jellyfin server, 12.4 or later, on the home network or behind an address
  of theirs. Blitfin finds servers that answer on the local network, signs in by name and
  password or by a code somebody signed in lets in (Quick Connect), and offers who signed
  in before.
- A living room: a television, a game controller of any common kind, nothing to type on.
  Typing happens on a board of keys on the screen.
- A desk: a window among others, a keyboard, a pointer, the system's media keys and its
  list of what plays.
- A browser: Blitfin as a page of static files, handed out by any web server.
- Other Jellyfin clients may steer Blitfin from afar (play this, pause, seek).

## Capabilities and Constraints

- **Where it runs**: macOS and Linux (Wayland and X11); Blitfin also as a page in a
  browser. Windows builds and runs, its controls not yet drawn over the picture
  (`docs/decisions/0060`). On Android phones and televisions that page goes inside an app
  (`docs/decisions/0080`): made, run on pretend ones only, and in a release as a package
  to install (`docs/decisions/0082`). On iPhone and iPad too
  (`docs/decisions/0083`): made, and run in Xcode's simulator only; a release has it as
  a file to install with a tool that signs it (`docs/decisions/0084`).
- **How it is drawn**: with GPUI, natively on a desktop and into one canvas in a browser.
  No web view, no HTML or CSS for the screens: a tool that inspects a page finds a canvas
  and a video element, nothing else. `web` above is the nearest of the values on offer; the
  look is the programs' own and the same everywhere.
- **What plays**: libmpv on a desktop, the browser's own video element in a page.
- **Blitfin does**: home with its shelves, libraries (order, which items, genre, year, first
  letter), a page about an item, search, collections and playlists, watched and favourite,
  playing a file as it is or converted by the server, audio and subtitle tracks, going on
  where it was left, skipping intros and credits, what is next, small pictures along the
  seek bar, a limit on quality, surround sound passed through undecoded.
- **Blit does**: plays what it is given, lists what a folder has to play, and keeps nothing
  between runs but how loud it plays.
- **Both**: every screen, list and action is reachable with a game controller, with the
  keyboard and with a pointer, and each screen says what the keys or buttons do there
  (`docs/decisions/0035`, `0057`). Blitfin's are reachable with four arrows, a key to
  accept and one to go back as well, which is all a television's remote has
  (`docs/decisions/0081`). Everything can be drawn bigger in six steps, the
  subtitles apart (`docs/decisions/0058`).
- **Licence**: GPL-3.0-or-later.
- **Not planned**: live television and recording, books, comics.
- **Later, and left room for**: music, and watching together (SyncPlay).
- **Decided about the screens** (2026-12-17): at home the libraries come last, under the
  shelves of what is new. (2026-12-25, in place of "picking a film plays it at once"):
  picking a card opens the page of the film or the show, where it plays; it plays at once
  only from the rows of what the user is in the middle of (`docs/decisions/0070`).
- **Undecided**: how the page is hosted beyond static files; an installer for Windows;
  where the programs are handed out beyond the releases of their repository on GitHub
  (`docs/decisions/0061`); the identifiers below are "for now".

## Brand Commitments

- **Names**: Blit, the player; Blitfin, the Jellyfin client (settled 2026-12-03).
- **Identifiers**: `dev.jcquintas.blit` and `dev.jcquintas.blitfin`, for now.
- **Icons**: square blocks on a dark tile, a triangle for Blit and a fin for Blitfin
  (`tools/package/icons/`, picked 2026-12-17, `docs/decisions/0059`).
- **Voice** (inferred from the screens as they are and from `docs/decisions/0057`, not
  confirmed as a commitment): plain words and short whole sentences, what is wrong said
  where it is wrong, no jargon of the server's shown where a plainer word exists.

## Evidence on Hand

- `docs/bench/2026-12-11-macos-arm64.md`: memory, processor, start and frames of both
  programs on one Mac.
- `docs/bench/2026-12-16-web-chromium.md`: the page beside the server's own web client.
- **No comparison with Jellyfin Desktop has been made.** Nothing may say "lighter than" it
  with a number until one is.
- `docs/decisions/`: every decision and what was seen for it. `docs/qa-checklist.md`: what
  no person has tried yet. `docs/linux-runs.md`: what ran on Linux.
- `docs/icon-drafts/sheet.png`: the icons that were offered, at the sizes an icon is seen
  at.
- The only media and pictures on hand are made-up test patterns
  (`spikes/fixtures/make-media.sh`). There are no users besides the author, no words from
  any, no press, no public page, no real posters to show: none of these is to be made up.

## Product Principles

1. **Couch and desk are equal.** Whatever can be done can be done with a controller, with
   keys and with a pointer. The screen says how to somebody at a controller, in few words,
   and to somebody at the keys when they ask (`?`): nothing that says what to press stands
   there unasked (docs/decisions/0067).
2. **Two programs, one core.** What is not about a server belongs to the player and works
   without one. Blit never learns of Jellyfin.
3. **Light is the point.** Drawn natively, no web view. What costs memory, time to start
   or work at rest has to be worth it, and is measured.
4. **The shortest way to playing wins.** Picking something plays it; more about it is there
   for whoever asks.

## Accessibility & Inclusion

The bar, kept as it is (confirmed 2026-12-21):

- Text contrast of WCAG AA at least. The text colours the screens have names for, on the
  grounds they have names for, measure 5.2 to 1 or more (2026-12-21). Text over a film's
  picture is outside that.
- Everything reachable by keyboard, by pointer and by game controller.
- Everything can be drawn bigger, in six steps, and the subtitles by themselves.
- **Known gap, not a requirement yet**: nothing is read out. GPUI gives a screen reader
  nothing to read, in a window or in a page. It waits on GPUI.

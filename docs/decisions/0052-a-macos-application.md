# 0052: A macOS application and its disk image

Status: accepted (2026-12-11). The macOS part of plan §6.6, "signed/notarized `.dmg`", as
far as it goes without a signing identity. First Blitfin only; Blit as well since it takes
a file from the system (ADR 0053), each with an image of its own.

## Decision

- **`python3 tools/package/macos.py` makes `Blit.app` and `Blitfin.app` and a disk image
  of each** under `target/package/`: the release build, an `Info.plist`, libmpv and every
  library it loads inside the application, and an image with the application and a link to
  `/Applications`. `--only` makes one of the two.
- **Blit says which files it opens**, so that the Finder offers it for them: what the
  system knows as film or sound, and, for what it has no kind for (Matroska, WebM, Ogg),
  the endings of Blit's own list (`PLAYABLE` in `crates/blit/src/files.rs`, which the
  script reads). Always as one of several (`LSHandlerRank` `Alternate`): installing it
  changes what no file is opened with.
- **The libraries are this machine's**: Homebrew's mpv and all that it depends on, found by
  following what each file says it loads (`otool -L`), copied into `Contents/Frameworks`,
  and every name by which one loads another turned into its place in there
  (`@executable_path/../Frameworks/…`). Search paths of their own are taken out. The script
  stops if anything in the application would still load something from outside the system.
- **Signed ad hoc unless `--sign <identity>` says as whom.** Changing what a file loads
  breaks its signature, and an Apple silicon Mac runs nothing unsigned, so everything is
  signed anew from the inside out. With an identity the hardened runtime and a timestamp
  are asked for as notarizing wants them.
- **The identifiers are `dev.jcquintas.blit` and `dev.jcquintas.blitfin`**, the latter the
  one the settings are kept under (ADR 0007). The version is the workspace's.
- **The oldest macOS it claims to run on is the newest that any file in it asks for**, read
  from the files themselves and written into `Info.plist`.
- **Blitfin's `Info.plist` says why the local network is used**: the form looks for
  servers there (ADR 0039), and the system asks the user with that sentence.
- **What is inside is named**: `Contents/Resources/LIBRARIES.txt` lists every library with
  the Homebrew formula it is of, its version and its licence, beside the program's own
  `LICENSE`.

## Why not

- **A tool that does the bundling** (`dylibbundler`, `cargo-bundle`): one more thing to
  install for a walk over fifty files that a page of Python does, and that can then also
  check the result and say what is inside.
- **Leaving libmpv to the system**: an application that needs Homebrew and `brew install
  mpv` first is `cargo run` with an icon.
- **One image with both**: they are two products (ADR 0016), and whoever wants the player
  has no use for a Jellyfin client.

## Verification

2026-12-11, on an Apple silicon Mac with macOS 27.2 and Homebrew's mpv 0.42.0. The screen
was locked throughout, so no window was seen: every run was a scripted check without sound
and with settings of its own, read from what it printed.

| What | Result |
|---|---|
| the script, release build | `Blitfin.app` with 50 libraries, 89 MB (the program 23, the libraries 62), "for macOS 27.2 or later"; the image 40 MB |
| `plutil -lint`, `codesign --verify --deep --strict` | both pass; the signature is `adhoc`, the identifier `dev.jcquintas.blitfin` |
| `spctl --assess` | rejected, as whatever is not notarized is |
| the program inside, the grid for 5 s, the loader told to name what it loads | home with its 5 items; 50 libraries from the application, the others the system's, none from Homebrew's directory |
| the same, a movie played | plays (5.40 s after 6 s; no frame drawn, the screen being locked), nothing from Homebrew's directory again |
| the same where Homebrew's directory cannot be read (`sandbox-exec`) | the grid again; an episode plays with its English subtitles on (7.62 s after 8 s) |
| for comparison, there, the program as `cargo` builds it | does not start: "Library not loaded: /opt/homebrew/opt/mpv/lib/libmpv.2.dylib" |
| the image mounted out of sight, the application in it started with `open` | starts, home with its 5 items; unmounted again |

Of the 51 files of code, 37 ask for macOS 27.0 and 9 for 27.2, libmpv among them; the
program itself asks for 11.0.

Later the same day, both applications, the screen unlocked:

| What | Result |
|---|---|
| the script, release build | `Blit.app` 80 MB, its image 37 MB; `Blitfin.app` 89 MB, its image 40 MB; 50 libraries each |
| Blit's `Info.plist` and signature | pass as Blitfin's do; two kinds of document, both `Viewer` and `Alternate` |
| Blit inside, a folder, the loader told to name what it loads | the list; 50 libraries from the application, none from Homebrew's directory |
| Blit where Homebrew's directory cannot be read, a movie with subtitles, a picture | plays, 147 frames; the subtitle's text is in the picture, so its font is the system's |
| Blit's image mounted out of sight, the application started with `open` and a file | an MP4 plays (146 frames); a Matroska file plays, and `escape` leads to the list of its folder, on it |
| the same with nothing | the list of the user's `Movies` |
| `Blit.app` started with an MP4, and four seconds on a Matroska file opened with it by `open -a` | the same program takes it: the Matroska file plays, 6.00 s in after ten |
| Blitfin's image, the same way | home with its 5 items, as before |
| the system told of `Blit.app`, then asked what it offers (`NSWorkspace`) | Blit among what is offered for a Matroska file and for an MP4, for neither the program it opens by itself; not offered for a subtitle file or a text |
| the system made to forget it again | no longer offered |

## Not done, not verified

- **No signing identity, no notarization.** On another Mac a downloaded copy is refused
  until its user allows it in the system's settings. Signing as a developer takes an Apple
  developer account; `--sign` is there for it and was never run with one. The hardened
  runtime may want leave for what libmpv's Lua does at run time; that shows only then.
- **For this machine's kind only**: Apple silicon, and macOS as new as the libraries
  Homebrew has here. Something to hand out needs libmpv and FFmpeg built for the purpose,
  for both processors and for an older system, and without the encoders a player has no
  use for (x265, SVT-AV1 and x264 alone are 12 of the libraries' 62 MB). That is the
  "libmpv sourcing" of the plan, still open on every platform.
- **The licences are listed, not met.** Several of the libraries are under the GPL or the
  LGPL: whoever hands the image out has to offer their source as built. The list says what
  they are; nothing here fetches or keeps that source.
- Blit is also offered for files whose names end in `ts`, which are films to it and
  programs to others. As one of several, like every player that takes them.
- The Finder's own "Open With" was never used by a person, and the system was made to
  forget the application after it was asked.
- `hdiutil create`, which makes the image, is marked as deprecated on macOS 27 in favour of
  `diskutil image create`. It works, and older systems have nothing else.
- **No icon.** (Since then each has one: ADR 0059.)
- Never started by a double click, never opened from a downloaded copy, never run on a
  second Mac: `docs/qa-checklist.md`.
- Windows packages: not begun. Linux has a Flatpak of each (ADR 0056).

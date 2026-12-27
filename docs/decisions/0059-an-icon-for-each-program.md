# 0059: An icon for each program

Status: accepted (2026-12-17); in the brand's colours since 2026-12-27 (below: "The
colours, again"). Neither program had one (ADR 0052 and 0056 say so under what
they left). Three were drawn for each to pick from (`docs/icon-drafts/`, `sheet.png` there
shows them at the sizes an icon is seen at), and the second was picked: "B: square blocks".

## Decision

- **Both are of the same square blocks on the same dark tile**, in the blues the programs'
  own accents were then (`crates/app/src/theme.rs`), fifteen blocks each. Blit's make the
  triangle that means play. Blitfin's make a fin. The tile is the shape and the place
  macOS gives an icon in its square (824 of 1024, rounded), with nothing behind it.
- **They live in `tools/package/icons/`**: `blit.svg` and `blitfin.svg`, which are the
  drawings, and beside each a picture of it of 1024 by 1024 (`.png`), for what takes no
  drawing. The pictures are the drawings as Chromium draws them at that size without a
  window, over nothing; whoever changes a drawing makes its picture anew.
- **macOS**: `tools/package/macos.py` makes `Contents/Resources/<program>.icns` from the
  picture, in the ten sizes an application's icon is asked for in (`sips`, `iconutil`,
  both the system's own), and `Info.plist` names it.
- **Windows** (2026-12-21, ADR 0060): `<program>.ico` beside each picture, the tile cut
  out of the margin macOS wants around it and made 16, 24, 32, 48, 64 and 256 pixels
  wide (`ico.py` there, with `sips`). Each program's build script puts it into the
  program's file, from where its windows, the taskbar and a folder take it.
- **Flatpak**: each manifest installs the drawing as
  `share/icons/hicolor/scalable/apps/<identifier>.svg`, and the entry for the desktop
  names it (`Icon=`).
- **The page**: `web/build.sh` copies Blitfin's as `icon.svg` and `icon.png`, and the page
  names the drawing for a browser that takes one, the picture for one that does not, and
  the picture again for a home screen.

## Left

- **Blitfin's reads as a chart of bars at 16 and 32 pixels**, where the fin's curve is three
  steps. Said when it was picked; it was picked all the same. Blit's stays a triangle down
  to 16.
- **The small sizes are the big one made smaller**, not drawn for their size: at 16 pixels
  a block is a pixel and a half.
- **A program started with `cargo run` has none**: a window takes its icon from the
  package it came in. So has Linux outside a Flatpak. On Windows the icon is in the
  program itself, however it was started.
- **No picture of the program for a software centre** (`metainfo.xml`): ADR 0056.

## What was seen

On 2026-12-17, on an Apple silicon Mac with macOS 27.2, unless said.

| Run | Result |
|---|---|
| each picture made 128, 64, 32 and 16 pixels wide by `sips`, looked at | Blit: the triangle at each; Blitfin: the fin to 64, bars under it |
| `python3 tools/package/macos.py --debug` | both applications and their images; in each `Resources` an `.icns` (151 kB, 148 kB) that `iconutil` takes apart into ten pictures; `CFBundleIconFile` in `Info.plist`; `codesign --verify --deep --strict` holds |
| `web/build.sh dev`, the files asked of a server on this machine | `icon.svg` as `image/svg+xml`, `icon.png` as `image/png`; the page names three, and its console says nothing of a missing one |
| both manifests read by a YAML reader | read; the last command of each installs the drawing |
| 2026-12-21, on Linux: both Flatpaks built from `85c3ef8`, looked into, installed (`docs/linux-runs.md`) | the drawing in each package and among what it exports, byte for byte; the entry names it and `desktop-file-validate` has nothing to say; installed, the icon is among the installation's; each program starts |

Never seen in a Dock, a Finder window, a desktop's list of programs or a browser's tab:
`docs/qa-checklist.md`.

## The colours, again (2026-12-27)

The look of 0068 gave the programs another colour, and the mark they draw themselves
(`parts::mark`) took it. The icons did not, and release 0.3.0 still had them blue: "apps
icons are still the old color". Now the drawings have what `theme.rs` has: the columns
are `MARK`, first to last, the tile `GROUND` and its edge `LINE`. The shapes are as
they were. The pictures were drawn anew from the drawings, the icons for Windows made
from those (`ico.py`), and the ground behind the icon on a television's launcher
(`tools/package/android/banner.xml`) is the tile's. Every package takes its icon from
these files when it is made, so the next release has them.

## A phone's own (2026-12-27)

The picture has its tile in a margin, see-through around it, as macOS wants an icon. A
phone does not: Android's launcher set the picture on a white plate, tile and all, and
iOS filled the margin white, a frame around the tile. Each is given what it asks for,
made from Blitfin's drawing when the package is made, so there is still one drawing:

- **Android** takes the blocks alone as a drawing of its own, three quarters their size
  (what a launcher's shape always shows), over the tile's colour, which the launcher
  cuts to its shape, and the blocks alone again for a launcher that colours icons
  itself (`tools/package/android/icon.py`). The banner's ground is that same colour.
- **iOS** takes a picture of 1024 by 1024 with the tile grown to its edges and nothing
  see-through (`tools/package/ios/icon.swift`), and rounds the corners itself. That is
  also the icon TestFlight and the store ask for.

Seen in the SDK's emulator's list of apps (Android 16) and on a simulated iPhone's home
screen (iOS 26.3): the tile fills the icon's shape in both, with no white about it. Not
seen on a device, nor coloured by a launcher.

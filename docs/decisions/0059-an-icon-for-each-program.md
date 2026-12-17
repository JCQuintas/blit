# 0059: An icon for each program

Status: accepted (2026-12-17). Neither program had one (ADR 0052 and 0056 say so under what
they left). Three were drawn for each to pick from (`docs/icon-drafts/`, `sheet.png` there
shows them at the sizes an icon is seen at), and the second was picked: "B: square blocks".

## Decision

- **Both are of the same square blocks on the same dark tile**, in the blues the programs'
  own accents are (`crates/app/src/theme.rs`), fifteen blocks each. Blit's make the
  triangle that means play. Blitfin's make a fin. The tile is the shape and the place
  macOS gives an icon in its square (824 of 1024, rounded), with nothing behind it.
- **They live in `tools/package/icons/`**: `blit.svg` and `blitfin.svg`, which are the
  drawings, and beside each a picture of it of 1024 by 1024 (`.png`), for what takes no
  drawing. The pictures are the drawings as Chromium draws them at that size without a
  window, over nothing; whoever changes a drawing makes its picture anew.
- **macOS**: `tools/package/macos.py` makes `Contents/Resources/<program>.icns` from the
  picture, in the ten sizes an application's icon is asked for in (`sips`, `iconutil`,
  both the system's own), and `Info.plist` names it.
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
  package it came in. So has Linux outside a Flatpak, and Windows, which has no package.
- **The Flatpaks were not built again with it.** The manifests still read as YAML and the
  line added is an `install` of a file the build has; the eleven minutes each on a
  borrowed machine were not spent on that. The next build shows it.
- **No picture of the program for a software centre** (`metainfo.xml`): ADR 0056.

## What was seen

All on 2026-12-17, on an Apple silicon Mac with macOS 27.2.

| Run | Result |
|---|---|
| each picture made 128, 64, 32 and 16 pixels wide by `sips`, looked at | Blit: the triangle at each; Blitfin: the fin to 64, bars under it |
| `python3 tools/package/macos.py --debug` | both applications and their images; in each `Resources` an `.icns` (151 kB, 148 kB) that `iconutil` takes apart into ten pictures; `CFBundleIconFile` in `Info.plist`; `codesign --verify --deep --strict` holds |
| `web/build.sh dev`, the files asked of a server on this machine | `icon.svg` as `image/svg+xml`, `icon.png` as `image/png`; the page names three, and its console says nothing of a missing one |
| both manifests read by a YAML reader | read; the last command of each installs the drawing |

Never seen in a Dock, a Finder window, a desktop's list of programs or a browser's tab:
`docs/qa-checklist.md`.

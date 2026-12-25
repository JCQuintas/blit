# What was run on Windows

Nobody at hand has a Windows machine. The programs are built and tried there in a virtual
machine, and this file says when and what, so that a decision record need not repeat it
(`docs/linux-runs.md` does the same for Linux).

How: Windows 11 Enterprise, Microsoft's evaluation of 90 days, for x86-64 under QEMU with
KVM (four processors, 8 GB, a disk of 42 GB, a firmware with secure boot and a software
TPM), in a container on a borrowed Linux machine. It is installed unattended, with an
account of the machine's own and an SSH server that only the container reaches. Windows
Defender, the firewall and Windows Update are as they come. The machine has no graphics
card: GPUI and mpv both draw with Microsoft's software adapter, so nothing here says how a
card decodes, how evenly frames come, or what HDR looks like.

What it takes to build is Visual Studio's build tools (the C++ tools for x64 and a Windows
11 kit) and rustup; to run, the mpv project's own libmpv (`docs/building.md`). The sources
go in as an archive of a commit. A program started over SSH has no desktop to open a window
on: the scripted checks are started as a task of the account that is logged on at the
screen, and what they show is looked at as pictures of the virtual machine's screen, taken
from outside. `--shot` does nothing there yet.

## 2026-12-21, at `ab8c68e` and what the next commit changed (the first build)

Recorded in `docs/decisions/0060-windows-a-first-step.md`. Windows 10.0.26300; MSVC
14.44.35207, the Windows kit 10.0.26100, Rust 1.100.0;
`libmpv-v0.42.0-dev-gaf4a2cd74-50751117642-x86_64-w64-mingw32-gpl.zip` (68,181,259 bytes,
SHA-256 `8a01b466b84188912ecbd615114039951043ad9b5d3ef05801b6754675372f8e`, as its release
says), of which `libmpv-2.dll` alone is used.

The build tools took 5 minutes to install; the first `cargo check` of everything, with what
it fetched, 13 minutes; building Blit after that under 3, Blitfin 1. Everything built with
debug information left out, for the disk: the Rust toolchain, what cargo fetched and what
was built came to some 6 GB.

| Step | Result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets -- -D warnings` | clean |
| `cargo build -p blit`, `-p blitfin` | both build and link, without a warning |
| `cargo test -p player -p jellyfin` | 117 pass |
| `cargo test -p player-mpv` | 30 pass: mpv loads, plays, seeks, switches tracks |
| `cargo test -p platform` | 14 pass: Windows lists the request that keeps the display on while it lives (`powercfg /requests`), Credential Manager keeps a secret, nothing is listed among what plays without a window |
| `cargo test -p app`, `-p blit` | 55 and 5 pass |
| `cargo test -p blitfin` | 54 pass and one fails, a test that took a home to be where the cache goes; put right, 55 pass |

| Run | Result |
|---|---|
| Blit with a clip of 20 seconds, `--check 24` | exit 0: `Using GPU: Microsoft Basic Render Driver`, seven tracks found, `VO: [gpu-next] 426x240`, `window 960 by 540`, `position=19.75s` |
| Blit with a folder | exit 0: `screen=files at="C:\\Users\\...\\Videos" items=2`; in the picture the list, its legend, and `Videos in C:\Users\...` above it |
| Blit, `t` after a while | `window 400 by 225, above the others` |
| Blitfin with nothing known | `screen=sign-in`; in the picture the form, whole |

With GPUI as it comes, the picture covers the controls. With its one word changed in the
sources cargo had fetched (docs/decisions/0060), in the virtual machine only:

| Run | Result |
|---|---|
| Blit with the clip, the pointer moved about by the script | in the picture, over the clip: what plays, the bar with the time and the buttons |
| the same, `shift-s` | the legend of keys over the clip as well |
| the same, the machine's own pointer moved over the picture, then pressed on the button that pauses | the controls come up; `paused=true position=14.25s` |
| the same, `f` | in the picture the clip fills the screen, the controls over it |
| Blit with a folder, Blitfin's form | as before: nothing of the desktop shows through a window that is now transparent |

And with the word back as it comes, the tree as the commit has it: the press of the
machine's pointer where the button is pauses all the same (`paused=true position=7.12s`),
the pointer turning into a hand over it, the controls unseen.

Not tried: sound (the runs open no audio device), a second display, a game controller,
anything a graphics card does.

## 2026-12-21, later: the package (the commit after `74af01a`)

The same machine. The sources of the commit, unpacked over the last ones; everything built
anew, since C's runtime now goes inside (`.cargo/config.toml`). GPUI as it comes.

| Step | Result |
|---|---|
| `cargo build --release -p blit`, before the change | builds in 7 minutes 22 seconds, its shaders compiled by `fxc`; the program asks for `VCRUNTIME140.dll` |
| `cargo clippy -p blit --all-targets -- -D warnings` | clean (2 minutes 33 seconds, from nothing) |
| `cargo test -p platform`, `-p blit`, `-p app` | 15, 6 and 55 pass |
| `tools\package\windows.ps1 -Mpv <the unpacked libmpv>` | 19 minutes, 18 of them building both programs from nothing. `Blit-0.1.0-windows-x64.zip`, 71,961,334 bytes, and `Blitfin-0.1.0-windows-x64.zip`, 75,073,183: in each one folder with the program (15,591,936 and 24,601,600 bytes), `libmpv-2.dll` (165,215,232), `LICENSE.txt`, `LIBRARIES.txt`, `mpv-LICENSE.GPL.txt`, `mpv-build-details.md` |
| `dumpbin /dependents` of the packaged programs | no `VCRUNTIME140.dll`, no `api-ms-win-crt-*`; `libmpv-2.dll` and libraries Windows has |

| Run | Result |
|---|---|
| the packaged Blit with the clip, `PATH` without libmpv | exit 0, `position=19.83s`. The first start took 65 seconds, the window not yet there after 12; the second 27, as a run of 24 does. In the picture the icon, in the title bar and the taskbar |
| the packaged Blitfin | `screen=sign-in`; its first start 35 seconds |
| a release Blit, output to a file, before the outputs were put back | exit 0, the clip in the picture, the file empty |
| the same after | `check:` lines and mpv's in the file |
| a release Blit from a console window, output not sent anywhere | its lines in that console, and no second console |
| Blit on `C:\Users\...\Videos`, `backspace` four times | `screen=files at="" items=3 selected=Some("C:")`; in the picture "Drives" over `C:/`, `D:/`, `E:/` |
| then `down enter` | `at="D:\\" items=0 problem=Some("The device is not ready. (os error 21)")`, said in the list |
| Blit with `BLIT_MEDIA_CONTROLS=1` | `listed=true`, exit 0, twice. The first time mpv began 9 seconds after the window, the second at once |

Not looked at: the panel Windows shows for what plays, the programs in a folder's list
(their icon there), a machine that never had Visual Studio's runtime, what Windows asks
when an unsigned program from a zip is first started.

## 2026-12-26, at `21aec41` and what the next commit changed (Blit's start and list, the typeface, how subtitles look)

ADR 0053, 0067, 0068, 0069. The same machine, started for this and shut down after; the
sources of the commit unpacked over the last ones, GPUI as it comes. Only Blit was built
(`cargo build --release -p blit`: 3 minutes 43 seconds; 39 seconds after the fonts
changed). The guest's disk had 8.4 GB left.

| Run | Result |
|---|---|
| Blit with a folder, `--check 14`, at `21aec41` | exit 0, `screen=files at="C:\\Users\\...\\Videos" items=3 selected=Some("Captures")`. Twice `failed to load font`: `"Archivo SemiExpanded"` and `"Archivo ExtraCondensed"`, weight 800. In the picture "blit" and "VIDEOS" thin, in Segoe UI; the rows in Archivo, "1 folder · 2 files", "in C:\Users\...", the folder's row with the sign that leads on, each file's size at its row's end, "Up" |
| the same, the two cuts asked for by their full names ("Archivo ExtraCondensed ExtraBold"), in the guest's sources only | the same two warnings, the same picture |
| the same with the files' families renamed (the next commit) | no warning. "blit" in the wide cut, "VIDEOS" in the narrow one |
| Blit with nothing | `screen=welcome asked=false`; the mark, "PLAY A VIDEO" in the narrow cut, the line under it, "Open…" white with the line around it |
| the episode with four subtitles, `s wait:2 space` | `paused=true position=13.25s subtitles=Some("English")`; in mpv's picture "Line 10", white with a dark line around it |
| the same, `s`, `shift-s`, down to the list's last row, `up up enter down enter down enter escape space` | `paused=true position=12.29s`; "Line 10" yellow on a dim box, nothing around the letters |

mpv says each time that it cannot load CUDA, there being no graphics card, and plays.
`dropped=` was 43 to 53 in twelve seconds, on the software adapter.

Not looked at: the subtitles' list and the controls, which the picture covers there
(docs/decisions/0060); Blitfin, which was not built this time; sound; a controller.

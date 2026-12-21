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

## 2026-12-21, at `9cf22af` and what the next commit changed (the first build)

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

Not tried: sound (the runs open no audio device), the system's media controls, a build to
be given out, a second display, a game controller, anything a graphics card does.

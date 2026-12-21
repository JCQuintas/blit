# 0060: Windows, a first step

Status: accepted (2026-12-21), **compiled for Windows and not yet run there**. ADR 0005 said
how the picture might be shown on Windows and that nothing was tested, for want of a
machine. This record is about getting to where it can be tested, and about the parts that
need no answer from that test.

## Decision

- **Windows is tried in a virtual machine**, asked for on 2026-12-21: Windows 11 for
  x86-64 under QEMU with KVM, inside a container on a borrowed Linux machine, as the Linux
  runs are (`docs/linux-runs.md`). It is Microsoft's evaluation of 90 days, installed
  unattended with an account of the machine's own. The other way open was Windows for ARM
  in a virtual machine on the Mac: quicker, but not the processor most people's Windows
  runs on.
- **What a virtual machine can show**: that everything builds, links and passes its tests;
  that a window opens and a picture plays, drawn by the processor (GPUI takes whichever
  Direct3D 11 adapter answers first, the software one too:
  `gpui_windows/src/directx_devices.rs` at the pinned revision); which of ADR 0005's ways
  puts the controls over the picture; the keyring, the display kept on, the system's media
  controls; a package installed and removed.
  **What it cannot**: decoding by a graphics card, HDR, how evenly frames come, full screen
  and a second display under a real driver, a game controller, sound. Those wait for a
  Windows machine, as hand checks.
- **The picture, to begin with, as on X11**: mpv is given the window's handle (`wid`) and
  draws into a child window of its own (`VideoSurface::Win32`), with `vo=gpu-next` as the
  plan's D3 has it. A child window covers what its parent draws, so nothing of the controls
  shows over the picture (ADR 0006 and 0017 say the same of X11). It takes no change to
  GPUI, and is what ADR 0005's first way starts from.
- **libmpv is named, not handed to the linker**: on Windows the declarations say which
  library they are in (`libmpv-2`, `raw-dylib`), and the compiler makes from them what the
  linker wants. Building takes no file of mpv's. Running takes `libmpv-2.dll` beside the
  program.
- **The display is kept on by a power request** (`PowerCreateRequest`, for the display and
  for the system), which the system lists with its reason (`powercfg /requests`), as
  `pmset` does on macOS. Not `SetThreadExecutionState`, which ADR 0030 named: that one
  belongs to the thread that called it and gives no reason.
- **The system's media controls are given the window**: Windows lists what plays by the
  window it belongs to, so `NowPlaying::new` takes the window's handle, which nobody else
  looks at. Until now none was passed, and the library that does the listing stops the
  program when it has none: Blit would have ended at the first thing it played there.
  Without a handle nothing is held, and a test says so.
- **A window stays above the others as Windows has it**, "topmost" (`SetWindowPos`), for
  the small player (`t`, ADR 0050), and says whether it is by its own style.
- **A path is made whole without `canonicalize`** on Windows (`std::path::absolute`, after
  asking whether it is there): what `canonicalize` gives begins with `\\?\`, which the list
  of files would show as it is.
- **No console window with the program.** A release build says that it is a program with a
  window (`windows_subsystem`), or Windows would open a console beside it; and whichever
  build it is asks for the console of whoever ran it (`AttachConsole`), since a scripted
  run prints what happened. A build for trying out keeps a console of its own.
- **Where things are kept was there already**: settings under `%APPDATA%\Blitfin`, what can
  be fetched again under `%LOCALAPPDATA%\Blitfin\cache` (`crates/blitfin/src/paths.rs`).

## Left

- **The controls over the picture** (ADR 0005). Its first way wants one argument of GPUI's
  changed, and Zed takes no contribution an agent wrote: whether to carry a changed copy of
  that one crate, or to ask for a setting upstream by hand, is to decide once the virtual
  machine has shown that it works.
- **A picture of the window for a scripted run** (`--shot`): nothing yet. A scripted run
  can be looked at from outside, as a picture of the virtual machine's screen.
- **Which libmpv**. mpv's own releases carry one for Windows, built by the project itself
  (`libmpv-...-x86_64-w64-mingw32-gpl.zip`, about 68 MB, made anew with every change to
  mpv); the builds its site points to first are other people's. Its own is the one to take.
- **The other drives.** Above the top of a drive are the other drives, which the list of
  files does not know of: something on another drive plays only when Blit is given its
  path. Left for the virtual machine, where a drive with nothing in it can be tried.
- **A package**, the icon inside the program file, the kinds of files Blit opens, a
  signature. The plan names MSI or MSIX. What makes an MSI (WiX) now asks who uses its
  built tool to earn money to accept a licence with a fee, from version 6 on; its version 3
  is no longer kept up. What makes an MSIX comes with Windows' own kit and costs nothing,
  but nobody can install an MSIX that is not signed by somebody their machine trusts. A
  folder in a zip takes neither, and comes first.
- **Blitfin does not check for Windows on a Mac**: the library its connections are
  encrypted with builds C for the target, which takes Windows' own compiler. Blit and
  everything under it check there (`cargo clippy --target x86_64-pc-windows-msvc`).

## What was seen

On 2026-12-21, on the Mac, for the target `x86_64-pc-windows-msvc`: `cargo clippy` with
warnings as errors passes for `player`, `platform` with its tests, `player-mpv`, `app` and
`blit`, each with its tests. Nothing of it has run: the tests that ask Windows what keeps
its display on and that nothing is listed without a window, and every picture, wait for the
virtual machine. What it shows goes here.

A release build does not check on a Mac: GPUI compiles its shaders for Windows with a
program of Windows' kit, when it is built to be given out.

Read, not run: the library for secrets takes Windows' Credential Manager unasked
(`keyring` 4.2.0, its default `v1`); GPUI puts its own manifest into the program file, for a
sharp picture on a display that scales (`windows-manifest`, on unless turned off), which
takes the resource compiler of Windows' kit to build; and a scripted run's verdict does not
hang on a picture of the window, only on whether what plays moved on.

# 0060: Windows, a first step

Status: accepted (2026-12-21), **built and run on Windows in a virtual machine**, and on no
Windows machine with a graphics card yet. ADR 0005 said how the picture might be shown on
Windows and that nothing was tested, for want of a machine. This record is about getting
to where it can be tested, what was written for it, and what the test showed
(`docs/windows-runs.md` has the runs).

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
- **The picture is a child window of mpv's**: mpv is given the window's handle (`wid`,
  `VideoSurface::Win32`) and draws there with `vo=gpu-next`, as the plan's D3 has it. The
  window is opened transparent and paints nothing where the picture is, as on Wayland.
- **Whether the controls show over it hangs on one word of GPUI's.** GPUI as it comes puts
  what a window draws *behind* the window's child windows
  (`CreateTargetForHwnd(hwnd, false)`, `gpui_windows/src/directx_renderer.rs`), so the
  picture covers the controls, as on X11 (ADR 0006, 0017): the pointer and the keys reach
  them all the same, unseen. With that word `true`, what the window draws goes above its
  children, and the controls, the lists and the legend show over the picture, in a window
  and full screen, under a hand's pointer as well as a script's. That is ADR 0005's first
  way, and it was seen to work. The same program does for both: nothing of ours is built
  differently for it. How the word is carried is left, below.
- **libmpv is mpv's own.** The mpv project builds one for Windows itself, in its rolling
  release (`libmpv-...-x86_64-w64-mingw32-gpl.zip`, about 68 MB, made anew with every
  change to mpv; the builds its site points to first are other people's). It holds one
  `libmpv-2.dll` of 165 MB that needs no other library beside it.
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
  run prints what happened. A build for trying out keeps a console of its own. Asking
  for the console points both outputs at it, whatever they were: what had been sent to a
  file or to another program is put back there afterwards, or a release build would say
  nothing to a script that reads it, which is what it did at first.
- **C's runtime is inside the programs** (`.cargo/config.toml`, `crt-static`). Built the
  usual way a program asks for `vcruntime140.dll`, which Windows does not come with: it
  starts only where something else installed that. Zed builds the same way.
- **The icon is in the program's file**, numbered 1, which is the one GPUI gives its
  windows and Windows shows in the taskbar and in a folder. Each program's build script
  puts it there (`tools/package/icons/into_program.rs`, with the resource compiler of
  Windows' kit, as GPUI does its manifest), from an `.ico` that is made from the icon's
  picture (ADR 0059).
- **Above the top of a drive are the drives** in Blit's list of files, on Windows only:
  up from `C:\` leads to a list of them, by the letters Windows says are taken
  (`GetLogicalDrives`, which reads no disk), and a drive with nothing in it says so when
  it is opened.
- **A package is a folder in a zip**, to begin with: `tools/package/windows.ps1` builds
  both programs to be given out and makes of each a folder with the program, `libmpv-2.dll`,
  both licences and mpv's list of what its library was built of, and a zip of the folder.
  Nothing is installed, and nothing is signed.
- **Where things are kept was there already**: settings under `%APPDATA%\Blitfin`, what can
  be fetched again under `%LOCALAPPDATA%\Blitfin\cache` (`crates/blitfin/src/paths.rs`).

## Left

- **How GPUI's one word is carried.** Zed takes no contribution an agent wrote. There are
  three ways, and until one is picked a build for Windows shows no controls over the
  picture:
  1. A copy of Zed's repository of the author's own with the word changed, which the
     workspace names instead of Zed's. The usual way, and the same sources on every
     system; one commit to carry along whenever GPUI is taken anew.
  2. The word changed in the sources as cargo fetched them, on the machine that builds
     for Windows, by a script that refuses unless the line is there exactly once. Nothing
     to keep anywhere, but a build that is not what the lockfile alone says. It is what
     the virtual machine was tried with.
  3. Waiting for GPUI to have it, which others have asked for already; see below. It can go
     beside either.

  As read on 2026-12-21: the word was `true` in GPUI until 2 November 2026, when it was
  made `false` for a web view in a child window to be seen (zed-industries/zed#66368). The
  GPUI this workspace names is of 30 November, the commit that made a page's window
  transparent, which Blitfin's page needs: an older one is no way back. GPUI has since
  moved out of Zed's repository into its own (zed-industries/gpui; Windows' part is
  `gpui_platform_windows` and `gpui_renderer_d3d11` there), where three requests to get
  this back are open and none has an answer from a maintainer: a setting on a window,
  `WindowOptions::draw_above_child_windows`, which names controls over mpv's picture as
  what it is for (#640, carried over from zed-industries/zed#66676); native views on
  Windows, drawn beneath what the window draws (#407); and `true` for every window again
  (#911). Any of them would do here. That repository wants a change to what GPUI offers
  talked about in a discussion first, not asked for in an issue, has no discussion of
  this one, and takes no conversation held by an agent. Taking GPUI from there is a move
  of its own, with other names for its parts.
- **A picture of the window for a scripted run** (`--shot`): nothing yet. A scripted run
  can be looked at from outside, as a picture of the virtual machine's screen.
- **The system's media controls, seen.** A run that asks for it says that it is listed
  among what plays, and nothing stops. The panel Windows shows for it and a keyboard's
  media keys were not looked at.
- **mpv's render API for Direct3D 11**, which this mpv has (`render_d3d11.h`): a way to
  the picture that would take no child window. Not looked at; the child window does.
- **Something that installs**, the kinds of files Blit opens, a signature. The plan names
  MSI or MSIX. What makes an MSI (WiX) now asks who uses its built tool to earn money to
  accept a licence with a fee, from version 6 on; its version 3 is no longer kept up.
  What makes an MSIX comes with Windows' own kit and costs nothing, but nobody can
  install an MSIX that is not signed by somebody their machine trusts. The zip takes
  neither; unsigned, Windows asks about the program the first time it is started.
- **The program's file says nothing of itself** but its icon: no name, version or maker
  for a folder's details or the list of what runs, which shows the file's name.
- **The package has GPUI as it comes**, so no controls over the picture, until the word
  above is decided.
- **A first start is slow** in the virtual machine, half a minute and more before the
  window, once for each new program file: the library is 165 MB, and Windows looks a
  new file over before it runs. Not measured on a real machine.
- **Blitfin does not check for Windows on a Mac**: the library its connections are
  encrypted with builds C for the target, which takes Windows' own compiler. Blit and
  everything under it check there (`cargo clippy --target x86_64-pc-windows-msvc`).

## What was seen

On 2026-12-21, on the Mac, for the target `x86_64-pc-windows-msvc`: `cargo clippy` with
warnings as errors passes for `player`, `platform` with its tests, `player-mpv`, `app` and
`blit`, each with its tests. Nothing of it has run: the tests that ask Windows what keeps
its display on and that nothing is listed without a window, and every picture, wait for the
virtual machine.

A release build does not check on a Mac: GPUI compiles its shaders for Windows with a
program of Windows' kit, when it is built to be given out.

Read, not run: the library for secrets takes Windows' Credential Manager unasked
(`keyring` 4.2.0, its default `v1`); GPUI puts its own manifest into the program file, for a
sharp picture on a display that scales (`windows-manifest`, on unless turned off), which
takes the resource compiler of Windows' kit to build; and a scripted run's verdict does not
hang on a picture of the window, only on whether what plays moved on.

### In the virtual machine

On 2026-12-21, Windows 11 Enterprise, the evaluation (10.0.26300), four processors and 8 GB,
no graphics card: GPUI draws with Microsoft's software adapter (Direct3D 11.1), and mpv with
its `gpu-next` over the same. Visual Studio's build tools (MSVC 14.44, the Windows 11 kit
10.0.26100) and rustup, nothing else: the library that encrypts Blitfin's connections builds
with those alone.

| What | Seen |
|---|---|
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` | clean, the whole workspace |
| `cargo build` of both programs | builds and links; no file of mpv's at hand while building |
| tests of `player`, `jellyfin`, `player-mpv`, `platform`, `app`, `blit`, `blitfin` | 276 pass, none fails |
| among them | mpv plays, seeks and switches tracks (30); Windows lists the request that keeps the display on, for as long as it lives; Credential Manager keeps a secret and gives it back; nothing is listed among what plays without a window |
| Blit with a clip | the window, the picture, played to its end |
| Blit with a folder | its list, under `Videos in C:\Users\...`, no `\\?\` before it |
| `t` while it plays | `window 400 by 225, above the others` |
| Blitfin with nothing known | the form to sign in |
| GPUI's word `true`: the pointer moved over the picture, by script and by the machine's own | the controls over the picture |
| the same, a press of the machine's pointer on the button that pauses | paused |
| the same, `f` | the picture fills the screen, the controls over it |
| GPUI as it comes: the same press, where the button is | paused, the controls unseen under the picture |

One test did not hold on Windows and was wrong, not the code: it looked for the cache under a
home, which Windows does not go by. It says so now, and a test of Windows' own places is
beside it.

mpv says, loudly, that it finds no decoder of a graphics card's: there is none in such a
machine. What a card decodes, HDR, how evenly frames come, sound, and a game controller wait
for a Windows machine (`docs/qa-checklist.md`).

### The package, the same day

The tree of the commit this was written with, built anew with C's runtime inside. The
release builds have GPUI as it comes.

| What | Seen |
|---|---|
| `cargo clippy -p blit --all-targets -- -D warnings`, the build script with it | clean |
| tests of `platform`, `blit`, `app` | 15, 6 and 55 pass; among them the drives Windows names, with the one the test runs from |
| `tools\package\windows.ps1` | both programs built to be given out (18 minutes from nothing; shaders compiled by the kit's `fxc`), two zips: Blit 72 MB, Blitfin 75 MB, a program of 15.6 and of 24.6 MB in them |
| what a program asks Windows for, before and after `crt-static` | before, `VCRUNTIME140.dll` and six of `api-ms-win-crt-*`; after, neither |
| the packaged Blit with a clip, libmpv nowhere but beside it | plays to the end; the icon in the title bar and the taskbar |
| the packaged Blitfin with nothing known | the form to sign in |
| a release Blit with its output sent to a file | at first nothing in the file, though it played; with the outputs put back, all of it |
| the same from a console that is seen, output not sent anywhere | says it in that console, and opens none |
| Blit, `backspace` four times from `C:\Users\...\Videos` | `screen=files at="" items=3`, on `C:`; in the picture "Drives", `C:/`, `D:/`, `E:/` |
| then `down enter`, into a drive with no disc | `The device is not ready. (os error 21)` in the list; no window of Windows' own |
| Blit asked to be among what plays (`BLIT_MEDIA_CONTROLS=1`) | `listed=true`, twice; the first time nine seconds went by before mpv began |

# 0056: A Flatpak of each program

Status: accepted (2026-12-16). The Linux part of plan §6.6, "Flatpak", as far as it goes
without Flathub: a file to install, built here, for each of the two programs (ADR 0016).

## Decision

- **`tools/package/flatpak.sh blit|blitfin` makes one file to install**,
  `target/package/<Name>-<version>-<processor>.flatpak`. `flatpak-builder` builds what the
  manifest in `tools/package/flatpak/` says, and `flatpak build-bundle` writes the result as
  one file, which names Flathub as where its runtime is to come from.
- **Two packages, `dev.jcquintas.blit` and `dev.jcquintas.blitfin`** (ADR 0007), a manifest
  each. What they share is a file each of them names: `mpv.yml` and `rust.yml`.
- **The runtime is freedesktop's, 26.08**, the newest. GPUI draws by itself and wants no
  toolkit's runtime; Wayland, X11, the keyboard's and the fonts' libraries, the graphics
  card's drivers and FFmpeg are in it, FFmpeg with the runtime's own extension for further
  codecs, which Flatpak installs beside it.
- **libmpv is built into the package**: mpv 0.42.0 as a library alone, without the player,
  Lua or JavaScript, and what it needs that the runtime lacks: libass, libplacebo, uchardet
  and libXpresent. The versions, and the commits and checksums they are held to, are those
  of Flathub's own package of mpv (`io.mpv.Mpv`) on the same runtime. It is the mpv that
  the Linux runs were made with (`docs/linux-runs.md`).
- **The Rust is the one `rust-toolchain.toml` names**, fetched as an archive with its
  checksum, used to build and left out of the package. The runtime's own Rust (the SDK's
  `rust-stable` extension, 1.98.0 on 26.08) is older than the pinned GPUI builds with.
- **Cargo fetches what `Cargo.lock` names while it builds** (`--locked`), GPUI's
  repository included: that module of the build is given the network.
- **What each may do** is what it does:

  | | Blitfin | Blit |
  |---|---|---|
  | a window: Wayland, X11 where there is none (`wayland`, `fallback-x11`, `ipc`) | yes | yes |
  | the graphics card, to draw and to decode (`--device=dri`) | yes | yes |
  | game controllers (`--device=input`, ADR 0035) | yes | yes |
  | sound (`--socket=pulseaudio`) | yes | yes |
  | the network | the server, and asking who is near (ADR 0039) | addresses to play |
  | files | none but its own | everything, to read (`--filesystem=host:ro`) |
  | the desktop's keyring (`org.freedesktop.secrets`, ADR 0019) | yes | no |
  | the desktop asked to keep the display on (`org.freedesktop.ScreenSaver`, ADR 0030) | yes | yes |
  | a name among what plays (`org.mpris.MediaPlayer2.<program>.*`, ADR 0048) | yes | yes |

  Blit reads everything because it is given a file by its path and then looks beside it:
  for subtitle files, and for what else the folder has to play (ADR 0053).
- **Settings go where Flatpak points `XDG_CONFIG_HOME` and `XDG_CACHE_HOME`**:
  `~/.var/app/dev.jcquintas.blitfin/`, without anything said for it (`paths.rs`).
- **A window says which program it is.** `app::run` takes the program's identifier and
  gives it to the window (`app_id` on Wayland, the class on X11). A desktop finds the
  program's entry by it, `<identifier>.desktop`, which each package brings: Blit's names
  the kinds of files it plays, as the endings of its own list (`PLAYABLE`) are known.

## Why not

- **Flathub, now.** It builds without a network, so every crate and GPUI's repository
  would have to be listed as sources (a generated file of some hundred entries, anew with
  every `Cargo.lock`); it wants a description of the program with pictures of it
  (`metainfo.xml`) and an icon, neither of which exists; and the repository has no public
  address to be built from. And its rules, as read on 2026-12-17, say that its manifests
  "must not contain AI-generated or AI-assisted content", that telling so does not exempt
  them, that what else of a program an AI wrote has to be told, and that no AI tool may
  open the submission or write its messages. These manifests were written by one. So they
  are for building here; the one for Flathub is a person's to write and to hand in, with
  the application's identifier shown to be the author's by a file on the domain.
- **The SDK's Rust.** It does not build the pinned GPUI (`DropGuard`, not yet stable in
  1.98.0), and what builds a release would otherwise change with the runtime instead of
  with `rust-toolchain.toml`.
- **FFmpeg built into the package**, as libmpv is. The runtime's is kept up to date by
  somebody else, decodes with the graphics card through the runtime's drivers, and is what
  Flathub's mpv uses too.
- **`--device=all`**, as Flathub's mpv has it: `dri` and `input` name what is used. `input`
  takes Flatpak 1.15.6 or newer.
- **Blitfin reading the disk.** It plays what a server has. Its settings and pictures are
  its own.
- **A package for each distribution, or an AppImage.** One Flatpak runs on all of them
  and brings the libmpv the programs were tried with; an AppImage would have to bring the
  graphics libraries too, or trust the host's.

## What was seen

Both built and run in a throwaway container (Arch, Flatpak 1.18.6, flatpak-builder 1.4.12)
on a machine with four cores and Intel graphics: under a compositor without a screen, with
a session bus, an unlocked keyring and a stand-in for a desktop's screen saver, Blitfin
against the Mac's test server through a tunnel. `docs/linux-runs.md` has the table.

- **The files** are of 10 MB (Blit) and 12.5 MB (Blitfin), 40 and 50 MB installed, beside
  a runtime of 725 MB and its graphics drivers that other programs share. Inside: the
  program, libmpv and the four libraries, the entry, and the licence of each part, which
  `flatpak-builder` gathers.
- **Installed from the file, each runs**: Blitfin shows the form, signs in, shows home with
  its pictures and plays a movie as it is; Blit plays a file, lists a folder and plays what
  is picked there. The graphics card decodes (`vaapi`), no frame left out. HEVC in ten
  bits, which this card does not decode, plays by the runtime's FFmpeg, whose list has
  AV1, VP9, AC-3, E-AC-3, DTS, TrueHD and the subtitles that are pictures too.
- **Each thing allowed does what it is for**, seen from outside the sandbox: the name
  among what plays is on the bus; the token is in the keyring, and the next run goes back
  in without a password; the stand-in is asked to keep the display on as playing starts and
  told when it ends; the compositor knows Blit's window by the identifier, under Wayland
  and under X11 (Blitfin's, set the same way, was not asked after); Blit reads the file and
  cannot write beside it. With the keyring's name taken
  away the sign-in is not kept and the form comes back; with the screen saver's, nobody is
  asked and it plays on.
- **Under X11**, with no Wayland to be had, both play, the picture over the controls as
  ADR 0017 has it.
- **The build stopped three times before it went through**, and three lines of the
  manifests are from that: mpv's output for X11 wants libXpresent; the SDK's Rust is too
  old; and `flatpak-builder` splits the debugging information off everything a module
  installs, after which the compiler no longer loads, unless told to leave that module
  alone. A fourth time it was the player: a libmpv without Lua knows no `ytdl` option, and
  the player would not start over it. That switch is now among those not every mpv knows.

## Not done

- **Not on Flathub, and these manifests never can be** (above): written by an AI, built
  with the network, no description of the program, no icon. A software centre shows a name
  and little else. (Since then each has an icon: ADR 0059.)
- **Never on a desktop, never by a person**: no double click, no "Open With", no keyring
  that asks, no sound heard, no game controller (the container could not read the
  machine's), no NVIDIA card. `docs/qa-checklist.md`.
- Without udev, as in a Flatpak, `gilrs` takes a tablet or a touchpad for a controller
  where the user may read every input device: as root, or in the group `input`
  (ADR 0035). Others are handed joysticks only.
- Only built for x86-64. `rust.yml` has the archive for 64-bit ARM with its checksum as
  published; nothing was built with it.
- The Rust's version stands in two places, `rust-toolchain.toml` and `rust.yml`, and
  nothing checks that they agree.
- Blit reads what `host` covers, which leaves out `/tmp` and the system's own
  directories. A file from there that a desktop hands over comes by another path
  (Flatpak's document portal); one named on a command line is not found.
- A scripted run's own picture (`--shot`) is taken by `grim`, which is not inside: it says
  so and goes on. Take the picture from outside.
- GPUI asks the desktop's portal for its settings (the theme, the pointer). The container
  had none; what a desktop answers was not seen.
- `flatpak-builder` makes sandboxes of its own, which a container has to be allowed
  (`--privileged`, in the runs here).

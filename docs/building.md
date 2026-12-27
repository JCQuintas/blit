# Building

Blit and Blitfin are one Rust workspace (`crates/`, the root `Cargo.toml`). What is not Rust
is **libmpv**, which plays everything, and on Linux a few libraries the window toolkit and
game controllers want. A build takes all of it from the system; only the macOS applications
and the Flatpaks (below) bring libmpv along.

The repository keeps its objects under SHA-256 (docs/decisions/0061): it takes Git 2.30 or
later to clone it.

## The toolchain

`rustup` reads `rust-toolchain.toml` and installs what it names (Rust 1.100.0 with `rustfmt`,
`clippy` and the `wasm32-unknown-unknown` target) the first time `cargo` runs inside the
repository. Run `cargo` from inside it for that reason.

```sh
cargo run -p blit -- <file or address>
cargo run -p blitfin
```

## libmpv

`crates/player-mpv` links the system's `libmpv` (`#[link(name = "mpv")]`): the library and,
to build, the linker's way to find it. No headers are needed, the declarations are written
out in `crates/player-mpv/src/ffi.rs`. Its `build.rs` asks `pkg-config` where `mpv`'s
libraries are and adds that to the linker's search; without `pkg-config` the linker's own
places have to do.

Version 0.42.0 is what was built against and run on both systems below. It takes 0.41 or
later for sound to be handed on undecoded from the middle of a file (docs/decisions/0045):
an older mpv goes by that switch from the next file on, and one test of `player-mpv` fails
there (`surround_sound_is_handed_on_undecoded_when_asked_and_only_then`).

### macOS

```sh
brew install mpv pkgconf
```

Homebrew keeps the library out of the linker's usual places, which is what `build.rs` and
`pkg-config` are for. Tried on Apple silicon.

Applications to start from the Finder, with libmpv and all it loads inside, and a disk
image of each (docs/decisions/0052):

```sh
python3 tools/package/macos.py            # --sign <identity>, or it is signed ad hoc
```

`target/package/Blit/Blit.app`, `target/package/Blitfin/Blitfin.app` and an image of each,
`target/package/<name>-<version>-<processor>.dmg`, come out. They are for this machine's
processor and its macOS or a later one, since the libraries are Homebrew's as installed
here. Not notarized.

### Linux

Arch, as the test runs use it (`docs/linux-runs.md`):

```sh
pacman -S --needed base-devel rustup git pkgconf cmake clang \
    mpv wayland wayland-protocols libxkbcommon libxkbcommon-x11 libxcb libx11 mesa libglvnd \
    vulkan-icd-loader vulkan-headers libva fontconfig freetype2 alsa-lib openssl
```

That set builds and runs; not every package in it was shown to be needed.

Debian and Ubuntu, as `.github/workflows/ci.yml` has it (this built, linted and tested the
workspace in an `ubuntu:24.04` container, whose mpv is 0.37; CI runs on Ubuntu 26.04, whose
mpv is 0.41):

```sh
apt-get install libmpv-dev libudev-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
    libx11-xcb-dev libxcb1-dev libfontconfig-dev libfreetype-dev
```

besides a C compiler and linker (`build-essential`) and `pkg-config`.

- `libudev` is for game controllers (`gilrs`).
- The picture on Wayland is drawn through EGL, loaded when the program runs (`libEGL`, from
  Mesa or the graphics card's own driver).
- On an immutable system (Fedora Silverblue, Bazzite) none of this can be installed on the
  host: build and run in a container, as the test runs do.

To run: a Wayland compositor, or X11 (where the picture covers the controls,
docs/decisions/0017).

A Flatpak of each program, libmpv inside (docs/decisions/0056):

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
tools/package/flatpak.sh blitfin          # or: blit
flatpak install --user target/package/Blitfin-<version>-<processor>.flatpak
flatpak run dev.jcquintas.blitfin         # dev.jcquintas.blit <file, folder or address>
```

That takes `flatpak` and `flatpak-builder` and nothing of the lists above: the build runs in
Flatpak's own SDK (freedesktop 26.08), which is installed from Flathub the first time,
3.3 GB with the runtime. It fetches the Rust that `rust-toolchain.toml` names (210 MB),
mpv 0.42.0 and four libraries it needs, and, through Cargo, the crates. The program alone
took eleven minutes on four cores of 2015. What is built stays under `target/flatpak` for
the next time. The file is of 10 to 13 MB and for this machine's processor; whoever
installs it gets the runtime from Flathub.

- A new Rust in `rust-toolchain.toml` goes into `tools/package/flatpak/rust.yml` too, with
  the archive's checksum.
- A scripted run works as elsewhere, what it is told coming after the identifier
  (`flatpak run --env=BLITFIN_SECRETS=file dev.jcquintas.blitfin --check 5`). Blitfin's
  settings are under `~/.var/app/dev.jcquintas.blitfin/config/blitfin`. `--shot` finds no
  `grim` inside: take the picture from outside.
- In a container `flatpak-builder` wants to be let make sandboxes of its own
  (`podman run --privileged`).
- Not on Flathub, and never installed on a desktop: `docs/qa-checklist.md`.

### Windows

Built and tried in a virtual machine (docs/decisions/0060, `docs/windows-runs.md`). A
machine needs Visual Studio's build tools (the C++ tools for x64 and a
Windows 11 kit) and rustup. Building takes no file of mpv's. Running, and the tests of
`player-mpv`, `app`, `blit` and `blitfin`, take `libmpv-2.dll` where Windows looks for
libraries: beside the program, or in a folder that `PATH` names. The mpv project's own
build has it (`libmpv-...-x86_64-w64-mingw32-gpl.zip` in its rolling release).

The controls show over the picture only where GPUI is built with one word changed
(docs/decisions/0060); as it comes, the picture covers them.

```powershell
powershell -ExecutionPolicy Bypass -File tools\package\windows.ps1 -Mpv <folder>
```

builds both programs to be given out and makes a folder and a zip of each under
`target\package\`, libmpv inside. `<folder>` is where mpv's package was unpacked: its
licence and its list of what it was built of go along. `-Only blit`, `-DebugBuild` as on
macOS. Nothing is signed. A program built for Windows has C's runtime inside
(`.cargo/config.toml`) and its icon (`tools/package/icons/`).

What is written for Windows can be checked on another system, without linking: after
`rustup target add x86_64-pc-windows-msvc`,
`cargo clippy --target x86_64-pc-windows-msvc -p blit -p platform --all-targets -- -D warnings`.
Blitfin does not check that way: what encrypts its connections builds C for the target.

## The web

Blitfin builds into a page (docs/decisions/0055; `docs/web.md` says how it is handed out and
what is different in a browser):

```sh
npm install --prefix web     # hls.js, and Playwright for the tests
web/build.sh                 # into target/web; `web/build.sh dev` is quick and not optimized
node web/smoke.mjs           # signs in to the test server from a browser and plays
```

Besides the toolchain that takes `wasm-bindgen-cli` in the version `Cargo.lock` has for
`wasm-bindgen` (`cargo install wasm-bindgen-cli --version 0.2.129 --locked`), and Node.js
for the two lines with it. The smoke test wants Playwright's browsers once
(`npx --prefix web playwright install chromium`).

The whole workspace is linted for the target, Blit and the player for mpv included, of
which nothing is left there:

```sh
cargo clippy --target wasm32-unknown-unknown -- -D warnings
```

`spikes/web` holds what was tried in a browser before, as its own workspace.

## Android

Blitfin's page goes into an Android package, for phones and televisions
(docs/decisions/0080), with the SDK's own tools:

```sh
web/build.sh
JAVA_HOME=/opt/homebrew/opt/openjdk@21 tools/package/android.sh   # target/package/Blitfin-<version>.apk
adb install -r target/package/Blitfin-<version>.apk               # onto a device that allows it
```

It needs a JDK, 17 or later (`brew install openjdk@21`), Python 3, and an Android SDK (`brew install
--cask android-commandlinetools`) with three parts, whose licence `sdkmanager` asks to be
accepted:

```sh
JAVA_HOME=/opt/homebrew/opt/openjdk@21 sdkmanager "platform-tools" "build-tools;36.1.0" "platforms;android-36"
```

To try it with no device, the SDK's emulator runs one without a window (`sdkmanager
"emulator" "system-images;android-36;default;arm64-v8a"` on a Mac with Apple's processor):

```sh
avdmanager create avd -n phone -k "system-images;android-36;default;arm64-v8a" -d pixel_7
emulator -avd phone -no-window -no-audio -no-snapshot -no-metrics -gpu host &
adb install -r target/package/Blitfin-<version>.apk
adb shell am start -n dev.jcquintas.blitfin/.Main
adb exec-out screencap -p > shot.png      # and `adb shell input tap|text|keyevent` to steer
```

The machine the emulator runs on is `10.0.2.2` in there. `-d tv_1080p` makes one the size
of a television.

The package is one for trying: signed with a key the script makes at its first run
(`target/package/android-debug.keystore`), so one from another machine does not install
over it. A release's is made by `tools/package/android.sh --release`, signed with the key
in the file `ANDROID_KEYSTORE` names (its password in `ANDROID_KEYSTORE_PASSWORD`), and
cannot be looked into; `ANDROID_API=36` before either names the version of Android it is
made for, where the SDK has several (docs/decisions/0082, which also says how the key is
made). `node web/look.mjs --touch --size=915x412` shows the page as a phone has it,
without one.

## iOS

Blitfin's page goes into an iOS app too, for iPhone and iPad (docs/decisions/0083), from
a project of Xcode's that the script builds with no window
(`tools/package/ios/Blitfin.xcodeproj`):

```sh
web/build.sh
tools/package/ios.sh          # target/package/ios/Blitfin.app, for Xcode's simulator
tools/package/ios.sh --device # the same for an iPhone or iPad, signed by nobody,
                              # and target/package/Blitfin-<version>.ipa
```

The `.ipa` is what a release has (docs/decisions/0084): a file for a tool that signs it
with the account of whoever installs it (AltStore, SideStore, Sideloadly).

It needs Xcode, with its first launch finished (`sudo xcodebuild -runFirstLaunch`).

An app runs on a device only when signed with an account of Apple's, which nobody here
has tried. Two ways, both after `tools/package/ios.sh` ran once (it makes the icon the
project looks for) and with the account signed in to Xcode (Settings, Accounts):

- In Xcode's window: `open tools/package/ios/Blitfin.xcodeproj`, the target "Blitfin",
  "Signing & Capabilities", pick the team; then the device at the top, and Run. Xcode
  writes the team into the project: keep that out of a commit.
- From a command line: `IOS_TEAM=<the team's ten letters and digits>
  tools/package/ios.sh --device`, then `xcrun devicectl device install app --device
  <the device's name> target/package/ios/Blitfin.app`.

The device has to allow it first (Settings, Privacy & Security, Developer Mode).

To try the simulator's app with no window (a device of its own for the trial; `simctl
list devicetypes` and `runtimes` say what there is):

```sh
device=$(xcrun simctl create blitfin-try "iPhone 17" com.apple.CoreSimulator.SimRuntime.iOS-26-3)
xcrun simctl boot "$device"
xcrun simctl install "$device" target/package/ios/Blitfin.app
xcrun simctl launch "$device" dev.jcquintas.blitfin
xcrun simctl io "$device" screenshot shot.png
xcrun simctl delete "$device"        # shut down first: xcrun simctl shutdown "$device"
```

`SIMCTL_CHILD_BLITFIN_QUERY=item=S02E02` before `launch` is what the page's address
takes (`docs/web.md`). Nothing in the simulator can be touched from a command line. The
app made for it runs in the page whatever is written to `tmp/ask.js` in its data folder
(`xcrun simctl get_app_container "$device" dev.jcquintas.blitfin data`; the body of a
function, which may `await`) and writes what that returns to `tmp/answer.txt`; what the
page complains of goes to `tmp/page.log`, and `blitfinTrial.wide(true)` in the page
turns the device on its side.

Where Xcode has not finished its first launch, `xcrun simctl` stops and asks for an
administrator, and the project does not build.

## Before a commit

From the repository root:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo test
cargo tree -p blit -e normal | grep -i jellyfin   # has to print nothing
```

`cargo test` plays short clips with libmpv, without sound or picture. The tests against a
live Jellyfin server run only where `BLITFIN_TEST_SERVER` names one (see `CLAUDE.md`).

`.github/workflows/ci.yml` does the same on Linux, macOS and, but for the tests that
take libmpv, Windows. It has
never run: the repository has no remote yet.

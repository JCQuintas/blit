# Blit and Blitfin

Two programs on one core, drawn with [GPUI](https://www.gpui.rs) and
played by [mpv](https://mpv.io).

- **Blit** plays a file, a folder or an address.
- **Blitfin** is a client for [Jellyfin](https://jellyfin.org) servers (12.4 or later): sign
  in, find what the server has, play it, and keep the server told of what was watched and
  where it was left. It is also a page of static files for a browser.

Both are for a desk, with a keyboard and a pointer, and as much for a couch, with a game
controller. They run on macOS, on Linux (Wayland and X11) and on Windows.

This is early. Nothing is signed, so macOS and Windows ask before they start either, and on
Windows the controls are not drawn over the picture yet.

## Getting them

The [releases](https://github.com/JCQuintas/blit/releases) have a disk image of each for
macOS (Apple silicon), a Flatpak of each for Linux, a zip of each for Windows, and the page.
For Android phones and televisions there is Blitfin as an `.apk` to install. For iPhone
and iPad there is Blitfin as an `.ipa` that nobody signed: a tool such as AltStore or
SideStore signs it with your own Apple account and installs it.

## Building them

It takes Rust, which `rustup` installs as `rust-toolchain.toml` names it, and libmpv:
`docs/building.md` says what else, system by system.

```sh
cargo run -p blit -- <file, folder or address>
cargo run -p blitfin
```

## Where things are written down

- `PRODUCT.md`: who the programs are for, what they are and what they are not.
- `PLAN.md`: the plan they are built to. `docs/decisions/` has what was decided on the way,
  and overrides the plan where it says so.
- `docs/building.md`, `docs/web.md`: building and packaging, and the page.
- `docs/qa-checklist.md`: what a person still has to try by hand.
- `CHANGELOG.md`, once there is a release: what each brought.

## Licence

GPL-3.0-or-later: `LICENSE`.

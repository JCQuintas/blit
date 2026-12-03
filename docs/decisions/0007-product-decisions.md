# 0007: Product decisions (plan §11 questions)

Status: mixed, see each item (2026-11-29, updated 2026-12-03). Records the user's answers to the
plan's open questions and the working assumptions for the ones still open.

## Decided

- **Names: Blit and Blitfin** (Q4, settled 2026-12-03). Blit is the player: it plays a file or an
  address and knows nothing about any server. Blitfin is the Jellyfin client built on it, the one
  that syncs with a server.
- **Identifier: `dev.jcquintas.blit`, for now** (2026-12-04), on a domain the author already owns.
  No website is needed. It names where the program's settings live (`crates/app/src/paths.rs`).
  Nothing is released, so changing it later costs a rename.
- **Licence: `GPL-3.0-or-later`** (Q1, confirmed 2026-12-02). The app uses stock libmpv builds,
  which are GPL, and needs no custom LGPL libmpv per platform. GPUI is Apache-2.0, which combines
  with GPL version 3 but not with GPL version 2 alone. `LICENSE` holds the text.
- **Minimum Jellyfin server: 12.4** (Q2, confirmed 2026-12-02). Its OpenAPI spec is the one to
  check in. That spec documents no HLS routes; playback URLs come from `PlaybackInfo`.
- **Primary development OS: macOS** (Q3), with Linux machines available for testing.
- **Windows is tested later.** Step 2 proceeds with ADR 0005 still a proposal.

## Working assumptions, open to change

- **UI components: build our own** (Q5; the user leans this way). One fact weighs on it:
  `gpui-component` (v0.11.0) does not build against GPUI from the zed repository. It depends on
  republished crates (`gpui-pre`, `gpui-pre-platform`, `gpui-pre-web` at `=0.3.14`). Adopting it
  would replace our pinned GPUI (ADR 0001) with that snapshot, and web transparency (ADR 0003) and
  the `NativeView` API (ADR 0002) would then depend on what that snapshot contains. The first build
  needs a small set: button, text input, slider, list and grid, dialog, menu. It remains a
  reference for ideas, and the question can be reopened if the widget list grows.
- **Web hosting: static files first** (Q6, undecided by the user). Jellyfin's default CORS policy
  allows any origin, so a static bundle works behind the user's reverse proxy or on another origin
  with no server change. A server plugin that serves the bundle can come later without design
  changes.

## Repository structure

Question from the user: one repository, or a player in one and the Jellyfin integration in another?

**Proposed: one repository, one Cargo workspace, with the player as crates that know nothing about
Jellyfin.** The plan already draws that line: `player` depends only on `domain`, and `player-mpv`,
`player-html` and the platform video surfaces implement it (D2, §4.1).

- The player, GPUI pin and platform hosts will change together for a while. Two repositories would
  turn every such change into a coordinated release across both.
- A second, small binary in the workspace that plays a file or URL with the same crates gives the
  separation its test: if it needs anything from `jellyfin`, the boundary leaked. The spike's
  `video` binary is the start of it, and the benchmark gate (§6.7) needs one anyway.
  That binary now has a name, **Blit**. It does not exist as a program of its own yet: the one
  program, `blitfin`, also plays a plain file or address. `blit` splits off when the window code
  moves out of `app` into the `ui` crate, so that it can be built without the `jellyfin` crate.
- To keep the split honest, `domain` types the player uses (`QueueItem`, ids) must stay opaque to
  it: an id is a value to hand back, never something the player interprets.
- Extraction into its own repository stays cheap later, once the API has stopped moving or someone
  else wants to use the player.

## One app with sources, or two apps

Question from the user (2026-12-04): should the player accept plugins, with Jellyfin as a plugin
to it, instead of Blitfin being a second product?

**Proposed, not decided: one app, with sources built in behind one interface, and no plugins
loaded at run time for now.**

- The code already leans that way. The playback session asks where to play an item from and
  takes an answer from anyone (ADR 0008); when to report, who may issue commands and what the
  player can take are all free of Jellyfin. The app has a plain address and a server as two cases
  of one thing (`Origin` in `crates/app/src/window.rs`).
- A source is more than addresses. Jellyfin brings sign-in, browsing, a home screen, sync between
  viewers and remote control. As a Rust interface compiled into the app, a source can be as rich
  as it needs to be, on desktop and on the web alike.
- Plugins loaded at run time need two things that are not there: an interface that has stopped
  changing, and a way to load code. Rust has no stable binary interface; loading unsigned
  libraries is what macOS code signing exists to stop; plugins as WebAssembly modules would have
  to run inside the web build's own WebAssembly, and could draw nothing until an extension UI is
  designed. All of that is a product of its own.
- So: write the source interface when the second source appears (playing local files without a
  server, which is what Blit is), with Jellyfin as the first. Come back to run-time plugins when
  someone outside wants to add a source and the interface has held still for a while.
- If adopted, the names change meaning, not the code: one product, Blit, with `dev.jcquintas.blit`
  as its identifier; Blitfin is what the Jellyfin source is called, or is dropped.

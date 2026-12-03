# 0007: Product decisions (plan §11 questions)

Status: mixed, see each item (2026-11-29, updated 2026-12-03). Records the user's answers to the
plan's open questions and the working assumptions for the ones still open.

## Decided

- **Names: Blit and Blitfin** (Q4, settled 2026-12-03). Blit is the player: it plays a file or an
  address and knows nothing about any server. Blitfin is the Jellyfin client built on it, the one
  that syncs with a server. Bundle identifiers wait until a domain is chosen.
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

# 0007: Product decisions (plan §11 questions)

Status: mixed, see each item (2026-11-29). Records the user's answers to the plan's open questions
and the working assumptions for the ones still open.

## Decided

- **Name: Blitfin** (Q4). Bundle identifiers are not chosen yet.
- **Licensing: GPL is acceptable** (Q1), so the app uses stock libmpv builds, which are GPL, and
  needs no custom LGPL libmpv per platform. The exact identifier is not chosen. GPUI is
  Apache-2.0, which combines with GPL version 3 but not with GPL version 2 alone, so
  `GPL-3.0-or-later` is the natural choice. No LICENSE file is added until the user confirms it.
- **Primary development OS: macOS** (Q3), with Linux machines available for testing.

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
- **Minimum server version: 12.4.0** (Q2, not answered). It is the version the spike ran against
  and the spec that would be checked in. Supporting 10.x needs a second look at the API: 12.4's
  spec documents no HLS routes.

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
- To keep the split honest, `domain` types the player uses (`QueueItem`, ids) must stay opaque to
  it: an id is a value to hand back, never something the player interprets.
- Extraction into its own repository stays cheap later, once the API has stopped moving or someone
  else wants to use the player.

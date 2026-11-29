# 0004: UI state and render boundaries

Status: accepted (2026-11-29), tested on macOS. **Confirms plan decision D12 with one adjustment.**

## Context

D12 uses small GPUI entities as signal-like cells and expects that "a position tick re-renders only
the seek-bar view and a watched toggle re-renders only one card". GPUI at the pinned rev does not
work exactly that way:

- `cx.notify()` on a view marks that view **and every ancestor view** dirty
  (`Window::mark_view_dirty`). The ancestors' `render` runs again.
- A child view embedded with `.child(entity)` is re-rendered whenever its parent is. Only a view
  embedded with `.cached(style)` is skipped while it is clean. Caching needs a definite size.
- When a cached view is dirty and re-renders, GPUI re-renders **its whole subtree**, bypassing
  nested caches (`prepaint_view` sets `window.refreshing`).

## Decision

- Keep D12's model: small entities for hot state, small views as boundaries, no third-party
  signals runtime.
- **Embed every view that should be a boundary with `.cached(..)`.** A plain `.child(entity)` is
  not a boundary.
- **Cache at coarse boundaries next to hot views.** The library grid is one cached view, so a
  position tick skips it entirely.
- **Accept that a rare notify inside a cached subtree re-renders that subtree's visible part.** A
  watched toggle re-renders the visible cards (32 in the spike, bounded by virtualization), not
  5,000 and not 1.
- **Keep the ancestors of hot views thin.** The root re-renders on every tick; it should only
  compose cached children.
- **Throttle hot state before it reaches an entity.** mpv reports position once per frame;
  `PlaybackPosition` should update a few times per second.

## Evidence

`spikes/src/grid.rs`, 5,000 cards, counts of `render` calls:

| Child views embedded as | 20 position ticks | 1 watched toggle |
|---|---|---|
| All cached | seek bar 20, root 20, grid 0, cards 0 | cards 32, grid 1, root 1 |
| Cards and seek bar cached, grid not | seek bar 20, root 20, grid 20, cards 0 | cards 1, grid 1, root 1 |
| Nothing cached | seek bar 20, root 20, grid 20, cards 960 | cards 48, grid 1, root 1 |

## Consequences

- The `Signal`/`Memo`/`bind_stream` helper layer in §4.4 is unaffected.
- "Only one card re-renders" is available by leaving the grid uncached, at the cost of rebuilding
  the grid view and its row shells on every tick. We prefer the cached grid.
- The spike counted `render` calls. It did not measure frame time; scroll smoothness belongs to the
  benchmark gate (§6.7).
- Debug builds should keep render counters on hot views, so a missing `.cached(..)` shows up early.

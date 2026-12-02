# 0008: Player core is a state machine without I/O

Status: accepted (2026-12-02). Implements D2, D8 and D9 and the seams in plan §5.1, §5.2 and §5.7.
Deviates from the plan's sketch in the ways listed under "Decision".

## Context

The plan asks for a `player` crate that compiles for native and wasm, never depends on tokio (D5),
routes every playback mutation through a command bus with a pluggable authority (D8), can schedule
a command for a future instant, and has that timing unit-tested with a mock clock (§9). D5 proposed
a small `Spawner`/`Timer` trait to get there.

## Decision

- **`PlaybackSession` does no I/O, spawns nothing and never reads a clock.** Callers pass `now` to
  `dispatch`, `handle_player_event` and `poll`. `poll` applies scheduled commands that are due and
  returns the next deadline; arming a timer for it is the driver's job (the app on native, the web
  entry point in the browser). The crate therefore needs no `Spawner`/`Timer` abstraction, and a
  test's "mock clock" is just the `Instant` it passes in.
- **One type, not two.** The plan names a `PlaybackController` next to `PlaybackSession`. Queue
  commands and transport commands have to be applied by the same owner, so the controller is the
  session's `dispatch`: command → authority → player or queue.
- **The session asks for sources instead of fetching them.** When an item should play or be
  prefetched it emits `SessionEvent::SourceNeeded`; the driver negotiates playback with the server
  and answers with `provide_source`. Late answers for items that are no longer wanted are ignored.
  This is what keeps `player` free of anything Jellyfin.
- **Player events arrive out of band.** `Player` has no event method; each implementation gets a
  channel at construction, and the driver forwards events to `handle_player_event`.
- **`Instant` is `web_time::Instant`**, re-exported by the crate. `std::time::Instant` panics on
  `wasm32-unknown-unknown`.
- **`PlaybackAuthority::handle` takes the command by reference** and returns a `Disposition`:
  `Apply`, `Consumed` (forwarded or scheduled) or `Rejected`. Commands an authority schedules or
  applies through `AuthorityCtx` do not come back to it.
- **`Player::append` holds one upcoming item**; appending again replaces it. The session mirrors
  the queue's next item into the player after each `Loaded` and after queue edits.
- **No random source in the core.** `QueueId::fresh()` is a counter wrapped in a UUID, and
  `Shuffle` carries its seed, so shuffling is reproducible and nothing needs `getrandom` on wasm.
- **`unwrap`/`expect` are denied by clippy** outside tests, across the workspace (plan §12).

## Evidence

`cargo test` at the repository root: 12 queue tests and 7 session tests, including the three §5.7
seam tests against `FakePlayer`: an audio queue with no surface (next, previous, repeat, shuffle,
gapless hand-over), a stand-in SyncPlay authority whose commands run at the scheduled instant and
not before, and rate and buffering flowing end to end. `domain` and `player` also pass clippy for
`wasm32-unknown-unknown`.

## Consequences

- Every driver has three duties: forward player events, call `poll` at the returned deadline, and
  answer `SourceNeeded`. `player::fake::settle` is that driver for tests.
- `FakePlayer` is a public module of `player`, not test-only code, so the crates above can use it
  in their own tests.
- **Known gap:** if the item the player holds for a gapless change leaves the queue just before
  the current item ends, the player may start it briefly before the session replaces or stops it.
  Fixing that needs a way to withdraw an appended item, to be added with `player-mpv`.
- The second half of the third seam test, `set_rate` honored by the real mpv player, is still to
  be written with `player-mpv`.
- `VideoSurface` has the variants the spike proved (AppKit, Wayland, X11, DOM). Windows is added
  when ADR 0005 is settled.

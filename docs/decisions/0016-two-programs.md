# 0016: Two programs from shared parts

Status: accepted (2026-12-04). Carries out the user's decision that Blit and Blitfin are two
products (ADR 0007). Replaces the single `blitfin` program of ADRs 0013 and 0014, which also
played plain files.

## Decision

- **`crates/app` is a library**: what both programs are made of. It holds the player window (the
  playback session, the mpv player, its video view, the status label), the scripted check and
  logging. It knows no server.
- **`app::Source` is what a program plugs in**: where the things it plays come from. The window
  asks it what to play first (`open`), how to play an item the session asks for (`locate`, given
  what the player can take), tells it what the report schedule says is due (`report`), and lets
  it finish when playback ends (`finish`). Answers that take time are futures that end on the UI
  thread.
- **`crates/blit` is Blit**: `blit <file or address>`. Its source is that one file or address.
- **`crates/blitfin` is Blitfin**: `blitfin --server <address> --user <name> ...`. Its source is
  a Jellyfin server: sign-in, the search for an item, playback negotiation, the resume position
  and the reports, on the small tokio runtime it owns. It no longer plays plain files; that is
  what Blit is for.
- **The boundary is checked, not hoped for.** Blit must build without the `jellyfin` crate
  anywhere among its dependencies. CI runs `cargo tree -p blit -e normal` and fails if the word
  appears. Today it does not, and neither does tokio.
- **A scripted check opens no audio device.** `--check` used to mute a normal player; it now
  uses the player without audio output, which also works on a machine that has none.

## Verified

On macOS, after the split:

- Blit plays the 1080p clip under a scripted check and exits with 0; a file that is not media
  and wrong arguments are refused with words, and `blit --server` and `blitfin <file>` each say
  which program to use.
- Blitfin against the 12.4.0 test server behaves as before the split: one device id per
  installation, reports that arrive, and playback that resumes where it stopped (25.42 s, then
  30.92 s).
- Format, lint for the desktop and for wasm32, and all tests pass; both programs are an empty
  `main` on wasm32.

## Not done

- Blit has no settings, so it has no settings directory yet. Its identifier is
  `dev.jcquintas.blit`.
- The window is still the bare one of ADR 0013. The real interface (plan Step 3) will grow in
  `app` or in a `ui` crate beside it, and `Source` will grow with it: browsing has no place in
  it yet.
- Windows video output (ADR 0005). Linux followed in ADR 0017.

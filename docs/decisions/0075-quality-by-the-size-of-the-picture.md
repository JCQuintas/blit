# 0075: Quality by the size of the picture

Status: accepted (2026-12-26). Asked for: "the \"maximum quality\" is stupid, users dont
think of \"bitrate\" htey think of screen size. hd, uhd, 4k, etc". Replaces how a quality
is named in 0066 ("Original quality", "Up to 8 Mbps") and the row's name in 0073
("Maximum quality"); what 0042 says of how a limit is kept and applied stands.

A quality was a number of bits a second, which is how the server takes a limit and not
how anybody thinks of a video. Somebody who wants less than a file has knows the size of
picture they want: the television's, or one a slow connection carries.

## What the programs people know do

The places people watch at name a quality by how high its picture is, "1080p", "720p",
and the biggest by "4K", with the bits nowhere or small beside it. "HD" and "Full HD"
are what the same sizes are called on a television's box.

## Decision

- **Five to pick among, by size: "Original", "4K", "1080p", "720p", "480p".** In
  Settings the row is "Video quality", and what it does is said beside it, with the
  other names for the sizes ("1080p (Full HD)", "720p (HD)"). The player's list of
  options has the same five under "Quality".
- **A size is a limit on how wide the picture is, and on the bits with it**: 3840, 1920,
  1280 and 854 pixels, with 120, 40, 8 and 3 million bits a second. The width is the
  size's own, so a film cut wide and low is still of its size. The bits are plenty for
  the size: a file of that size plays as it is, and a bigger one is converted down to it.
- **The server is told both.** The bits as before (0042). The width as a condition the
  video has to meet to be played as it is, and as the most a conversion may be
  (`jellyfin::Limit`, `profile::device_profile`): a codec profile for video with
  `Width` no more than it, not required, so a file that does not say its width is not
  refused for that, and the same on each way to convert video.
- **What is kept is still the bits** (`k-max-bitrate`), and the size goes by them. A
  limit that is of no size, as one given on the command line may be, or one kept by an
  earlier version, is named by its bits ("Up to 20 Mbps") and holds as it did, with no
  limit on the width; it is offered in its place among the five until another is picked.

## Not done

- Every size is offered for every item, also those bigger than the file, which change
  nothing for it. To offer only what is below the item's own size the list has to know
  that size where it is built.
- No "Auto" that follows the connection: the limit is what somebody picked.

## How it was checked

Against the test server (Jellyfin 12.4.0), `cargo test -p jellyfin --test live
playback_negotiation`: a 4K file under "1080p" is converted, and the list the server
answers with says 1920 by 1080; a 1080p file under it plays as it is; under "720p" it is
converted to 1280 by 720. That the profile says the width of files and of conversions,
and nothing of width without a limit, and that a limit off the five keeps its name and
its place, are tests (`crates/jellyfin/src/profile.rs`, `crates/blitfin/src/server.rs`).
The row and the player's list in a browser without a window (`web/look.mjs`). Not tried:
a real 4K file on a real television.

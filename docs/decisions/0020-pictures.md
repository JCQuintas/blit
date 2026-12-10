# 0020: Pictures

Status: accepted (2026-12-04). The image pipeline of the plan (§4.1 `images`, §6.2), as far as
it can be built and checked before a screen shows pictures.

## Decision

- **An item carries its pictures as the server describes them.** `domain::MediaItem` has
  `primary_image` and `backdrop_image`, each a tag and, when the server has one, a blur hash.
  The tag changes whenever the picture does.
- **The client builds the address and fetches the bytes** (`crates/jellyfin/src/images.rs`):
  `/Items/{id}/Images/{Primary|Backdrop}?tag=…&maxWidth=…&quality=90`. The generated client
  only has JSON calls, so this one request is made by hand on the same HTTP client.
- **Pictures are asked for in a few fixed widths** (`images::request_width`: 120, 180, 240, 360,
  480, 720, 1080, 1920 device pixels; the next one up from what is shown). The exact width
  would make every window size a different picture to fetch and keep.
- **`crates/images` puts a cache in front of the fetch** (`Images::get`): a `BlobCache` keyed by
  server id, item, kind, tag and width. Because the tag is in the key, nothing ever has to be
  thrown out for being stale. A cache that fails is treated as one that is not there. The crate
  knows no server and no UI: the fetch is handed to it.
- **It hands out encoded bytes and decodes nothing.** GPUI decodes off the UI thread and keeps
  what it decoded; bounding that memory belongs with the first screen that shows many pictures,
  as does the glue to GPUI. No second, in-memory cache of encoded bytes: the disk is read off
  the UI thread and is fast enough until something shows otherwise.
- **Blur hashes are decoded here** (`images::blurhash::decode`), from the published description
  of the algorithm, to plain RGBA pixels. About seventy lines; no dependency.
- **The fixture movies have a poster and a backdrop** (`spikes/fixtures/make-media.sh`), a
  different test pattern each, so the test server has pictures and blur hashes at all.

## Verified

On the local Jellyfin 12.4.0 server, with the recorded answers refreshed from it:

- Each movie comes back with a poster, a backdrop and a blur hash for both, the hash listed
  under the picture's tag.
- A picture needs no sign-in: a client that never signed in gets it, as the spec says
  (`GetItemImage` has no security). With the tag in the address the answer is
  `Cache-Control: public, max-age=31536000, immutable`; without it only `public`.
- `maxWidth` scales down keeping the shape, and never up: the 600x900 poster comes as 120x180
  at 120 and as 600x900 at 4000; the 1280x720 backdrop as 320x180 at 320. An item that does
  not exist is 404 (an all-zero id is 400).
- The blur hash decoder against the server's own hashes: decoding the hash of a smooth poster
  gives its colours where they are (pink at top and bottom, green in the middle; the test pins
  three pixels that were compared with the poster scaled down). Encoding the three posters
  independently, by the same published algorithm, gives the server's average colour within a
  few units, and at a very small scale (about 8x12 pixels) the same strength and long runs of
  the same characters. So the server hashes a tiny version of the picture, and the alphabet,
  packing and order of components assumed here are the server's.
- Tests: the mapping from the recorded answer, an item without pictures or hashes, the
  request and its address (also behind a path prefix), the fixed widths, one fetch per size,
  tag, kind and server, a cache that survives the run, a failing cache, a failing fetch.
  Swapping the decoder's components or dropping a sign fails the decoder test.

## Not done, not verified

- (Done since, ADR 0021.) Nothing shows a picture yet. The decoded-picture memory bound, the
  GPUI glue and the blur placeholder on screen come with the first grid.
- Two requests for the same picture at the same moment both fetch it.
- (Done 2026-12-10.) The disk cache grows without bound (`FileBlobs`, ADR 0012). It now has
  a limit: `FileBlobs::prune` removes what was asked for longest ago until the cache is under
  a given size, a file's modification time being set whenever it is asked for. Blitfin prunes
  its pictures to 512 MB once at start, off the UI thread, and says at log level `info` how
  much is left. Tested with files of set ages; in a real run the figure it logs matched the
  directory. Not tried with a cache anywhere near the limit.
- Only the primary picture and the first backdrop. No logos, thumbs, people, chapters, and no
  pictures of a series for its episodes.
- Formats are whatever the server sends for the source (JPEG here). Pictures that need
  transparency, such as logos, will need a format asked for.
- `PrimaryImageAspectRatio` is only sent when asked for and is not asked for yet, so a card's
  shape is not known before its picture is.

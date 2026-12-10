# 0033: Pictures on the seek bar

Status: accepted (2026-12-10). The "trickplay thumbnails on the seek bar" of plan §6.3. The
time under the pointer was there already (ADR 0018).

## Decision

- **A source hands the pictures over with the item** (`app::Located::previews`): how they lie
  on their sheets (`domain::Thumbnails`: one every so long, so many across and down a sheet)
  and a way to fetch a sheet. The window keeps that by entry of the queue and gives the seek
  bar what goes with the entry that plays. Blit has none to give.
- **The seek bar shows the picture of the moment under the pointer**, above the time, 160
  points wide, around the pointer and no further out than the bar's ends. It is cut out of
  its sheet by showing the sheet through a window of one picture's size. Until the sheet is
  there the time stands by itself.
- **A sheet is fetched when a moment on it is first pointed at**, once. One that could not be
  had is not asked for again while the item plays. Three sheets are kept, those nearest the
  one fetched last, and all go with the item: decoded, a hundred pictures 320 wide are some
  23 MB.
- **What Jellyfin has** (12.4.0; `TrickplayInfoDto` and `GetTrickplayTileImage` in the spec):
  - An item says what there is under `Trickplay`: by media source, then by width, the size
    of a picture, how many a sheet has across and down, how many there are, and the
    milliseconds between them. One item asked for by itself has it; a listing only with
    `fields=Trickplay`.
  - A sheet is `/Videos/{item}/Trickplay/{width}/{number}.jpg` with `mediaSourceId`: a JPEG,
    always a whole sheet with the places past the last picture black, filled row by row.
    Without a token the answer is 401, unlike an item's other pictures; past the last sheet
    it is 404.
  - A server makes them only for libraries that ask (`EnableTrickplayImageExtraction`), by a
    task of its own, 320 wide, one every ten seconds, a hundred to a sheet unless told
    otherwise.
- **Blitfin asks for the item alongside asking how to play it**, so nothing waits longer
  than for the slower of the two, and takes what there is for the media source that plays.
  If that request fails, playback goes on without pictures. Of several widths it takes the
  narrowest that is at least 320, else the widest.
- **A scripted run can point**: `point:<x>,<y>` among the keys moves the pointer, through
  GPUI's own dispatch like the keys. Without it nothing of this shows in a run's picture.
- **The test server makes them** for both libraries: `spikes/fixtures/jellyfin_setup.py`
  turns the option on and runs the task.

## Verified

- Tests (2026-12-10). Where a moment is on its sheets, past the last picture and with
  nothing to find it on (`domain`). The size taken among several, the pictures of an item
  read from a recorded answer, an item without any, a sheet asked for by its address with
  the token, one the server does not have (`jellyfin`, against recorded answers). In the
  test window with a source of eighteen pictures on three sheets: the first pointing at a
  sheet fetches it and no later one does, the picture is above the time and around the
  pointer, it stays between the bar's ends, a sheet that fails leaves the time by itself and
  is not asked for again, and nothing is asked of the player. Of five sheets fetched one
  after the other the three nearest the last are kept.
- The real server (`cargo test -p jellyfin --test live`): the long clip has 36 pictures of
  320x178, one every ten seconds, ten by ten to a sheet; sheet 0 is a JPEG of 3200x1780;
  sheet 1 is not there; someone not signed in gets 401.
- Blitfin with real mpv on Linux (Wayland, headless; `docs/linux-runs.md`), the pointer moved
  by `point:` halfway through the run. The check line now says what the pointer shows:

  | Run | `pointed` |
  |---|---|
  | the long clip, the pointer in the middle of the bar | `3:12 with its picture` |
  | near the bar's left end | `0:04 with its picture` |
  | near its right end | `5:48 with its picture`; the picture ends where the bar does |
  | an episode of 20 s, which has two pictures | `0:10 with its picture` |
  | the long clip converted by the server (100 kbps) | `3:12 with its picture` |
  | on the bar, then off it | nothing |

  In the window's picture one frame shows above the time, whole and with nothing of its
  neighbours. For 3:12 it is the frame stamped 00:03:10, the same as the one cut by hand
  from column 9, row 1 of the sheet, and not the one before it.
- **Not seen in a window on macOS**: the Mac's screen was locked when this was built, and a
  window that is not drawn hears no pointer. The tests and the requests ran there.

## Not done, not verified

- No real pointer was used: the pointer was moved through GPUI's dispatch.
- Sheets are not kept on disk: each comes from the server again the next time the item
  plays.
- Blit shows none. mpv could make them for a file; nothing asks it to.
- Nothing shows when seeking by key, only under the pointer. When the next item starts while
  the pointer rests on the bar, its picture comes with the pointer's next move.
- The pictures are taken to be JPEGs, which is what Jellyfin sends.
- Only the one width a server makes by default was there to try, and only sheets with room to
  spare: an item with more than a hundred pictures (some 17 minutes) was not played.
- A library that makes none was not tried against a real server after the test server was
  told to make them; the tests cover an item without any.

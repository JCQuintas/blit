# 0053: Blit lists what there is to play, and takes a file from the system

Status: accepted (2026-12-11). Not in the plan, which knew one program. Blit is a product of
its own (ADR 0016), and one that is started from the Finder is started with nothing: until
now it then said how it is used and ended (ADR 0052, why Blit was not packaged).

ADR 0067 changed what Blit starts with: a line and a button for the system's dialog. The list is for a folder and for a controller.

## Decision

- **Started with nothing, or with a folder, Blit shows a list**: that folder's folders
  first, then its files that can be played, each kind by name. Names that begin with a dot
  are left out. With nothing it is the user's folder for films (`Movies` on macOS, `Videos`
  elsewhere), or the user's own where there is none.
- **Which files can be played is told by how their names end** (`mkv`, `mp4`, `flac` and
  the like, `PLAYABLE` in `crates/blit/src/files.rs`). Anything else can still be given on
  the command line, by the system or by a drop.
- **The list is Blit's own, for the keys, the pointer and a controller alike** (ADR 0035):
  arrows move, enter or right opens a folder or plays a file, backspace, left or escape go
  up a folder, on the one left; `home`, `end`, page up and down. A controller's accept and
  back, its shoulders for a page and its triggers for the ends. A click on a row opens it.
  The row the keys are on has the ring (ADR 0051), and the line at the bottom says the
  keys, or the buttons of the controller last used.
- **What is played from the list can be left**: escape, the controller's back or the arrow
  at the top left lead back to the list, on the file that played, and so does its end.
- **A file or address given on the command line plays as ever**, with nowhere to go back
  to: `blit <file>` is still a player and nothing else.
- **What the system hands over is played**: a file opened with Blit (on macOS from the
  Finder; GPUI's `on_open_urls`, which `app::run` now listens to and `app::opened` hands to
  whoever takes it), as the program starts or while it runs, and a file dropped on the
  window. A folder is listed instead. What played before stops.
- **The disk is read off the UI thread**: a folder's contents, and whether what was handed
  over is a file or a folder.

## Why not

- **The system's own dialog for opening a file**: no controller can work it, and under
  Wayland it takes a portal that not every desktop has. It could come beside the list, not
  instead of it.
- **Listing every file**: most of what is in a folder is nothing to play, and what mpv
  would make of each cannot be known without opening it.

## Verification

2026-12-11, macOS. Tests: what a folder is shown as having; what Blit starts with for an
address, a file, a folder, the system's kind of address for either, nothing, and what is
not there.

Scripted runs with the test media, read from the check's line:

| Run | Result |
|---|---|
| a folder | `screen=files`, its 3 folders, on the first |
| `down down enter` | inside the third, 120 entries |
| in Movies: `end enter`, `enter` | the file inside the last folder plays |
| then `escape` | the list of that folder again, on the file |
| `end backspace`, `backspace` | two folders up, each time on the one left |
| by controller: last, accept, accept, back, back | plays, then the list, then the folder above on the one left |
| a file on the command line, `escape` | plays on: nowhere to go back to, as before |
| nothing | the list of the user's `Movies` |
| a folder that is not there | refused before any window, with how it is used |
| a throwaway application around the program, a file opened with it by `open -a` | plays (5.88 s after 6 s) |
| the same, then `escape` | the list of the file's folder, on the file |

Seen in pictures: the list with the ring on the row the keys are on and the keys in the
bottom line; a list of 120 at its end after a controller's press, its last row ringed and
in view, the bottom line in the controller's words; the player opened from the list, with
the arrow back.

## Not done, not verified

- **Dropping a file on the window was never tried**: no script can drop.
- Blit is packaged since (ADR 0052), as an application that tells the system which kinds
  of file it opens. Nobody has picked it in the Finder's "Open With" yet.
- Started by opening a file, Blit begins with the list of the usual folder, which it reads,
  and plays the file a moment later.
- One file plays, and then the list is back: the next file of the folder does not follow.
- No pictures, sizes or dates in the list, one order, nothing typed to jump to a name,
  and no list of drives: other disks are reached by going up.
- An address cannot be typed in; it comes from the command line.
- Where the list was is not kept between runs.
- A long path in the heading is not shortened.
- Run on Linux since, by the keys and a controller, in pictures too
  (`docs/linux-runs.md`); not the file handed over by the system, which is macOS's way.
  Not built for Windows.

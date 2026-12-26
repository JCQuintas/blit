# 0063: What the player's bar and keys were missing

Status: accepted (2026-12-24); since 0078 the options' "Speed" row leads to a list of the
seven speeds, and accepting it opens that instead of going on to the next. The second
change after the look through every screen that
ADR 0062 tells of: the parts a player is expected to have and this one had not.

## Decision

- **How fast it plays** is picked from seven: 0.5, 0.75, 1, 1.25, 1.5, 1.75 and 2 times.
  `[` and `]` go slower and faster, as in mpv and VLC, and no further than the ends. The
  list that had the qualities has a row "Speed" that says what it stands at: left and
  right pick, enter and a click go to the next and round, and the list stays open, as with
  the size of subtitles. A controller gets there by the button that opens that list. What
  is not 1 is said after the name of what plays ("1.5×"). It holds for what plays next and
  is not kept between runs.
- **That list is "Options" now**, and always there: it has the speed where a source has no
  qualities to pick from, as in Blit. Its rows: the qualities, the speed, the small window.
- **A step back and one forward have buttons**, beside the one that pauses: what the arrow
  keys do (ADR 0057 wants something to click for whatever a key does; the seek bar was not
  the same thing). Not in a narrow window, and not before something is loaded.
- **What played to its end plays again** by the key, the button and the click that play:
  from its start. The button is an arrow that turns back, "Play again", and what plays is
  said to be "over". This is seen where the player has nowhere to go back to, as when Blit
  was given a file; elsewhere the player is left at the end.
- **What went wrong can be tried again.** The line that says it has a button "Try again":
  what plays is asked for anew and goes on from where it was, and where nothing was
  playing yet it is opened anew. Where nothing plays any more, the key and the button
  that play do the same. While it plays all the same, as when a file of subtitles did not
  come, pause stays pause. A problem is no longer said over the next thing that plays.
- **Something turns while it loads or waits for more**, in the middle of the picture. The
  words "loading" and "buffering" stay beside the name.
- **What a key just did is said on the picture for a moment** (1.2 seconds), in its middle:
  how loud ("Volume 70%", "Sound off") and how fast. A narrow window has no line for the
  volume, and neither shows while the bar is not looked at. Not for a drag, which the line
  shows, nor for a step, which the bar shows.
- **A long name is cut short** with three dots, and what it is doing stays said after it.
  It used to run out of the window.
- **The time said above the seek bar stays within the bar's ends**, as the small picture
  above it does.

## Checked

- Tests in `crates/app`: the speed by the keys, by the list's row with keys and with a
  controller, said after the name and on the picture; the list of options without
  qualities; a step by each button; play again by key and by button, with the turning sign
  while it loads; try again by its button while it plays, by the key where nothing plays,
  and the problem gone with the next thing; what is said for the volume and that it goes
  away.
- Scripted runs of Blit on macOS: the bar with the steps, the list of options on its row
  "Speed 1.5×" with what its keys do said above, a name of 150 letters cut short before
  "playing", a file played to its end ("over", the arrow that turns back), and "Volume 85%"
  in the middle of the small window, clear of the line of keys and of the bar.

## Left

- Sound that is passed through undecoded cannot be played faster or slower: what mpv makes
  of the two together was not tried.
- A click on the bar beside its buttons does not close an open list; one on the picture
  does.
- The time left instead of the length, a frame at a time, subtitles sooner or later: not
  built.
- The line of keys still says "pause" for the key that plays again.
- The text field and browsing: as ADR 0062 lists them.

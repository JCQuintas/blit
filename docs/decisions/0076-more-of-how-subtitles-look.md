# 0076: More of how subtitles look, and a picture under the line that shows it

Status: accepted (2026-12-26). Asked for: "seems the subtitles options dont fully work eg
background dim vs black seem same, thouigh it could be the example background, also we
need them to have more config options. Also add an actual image as the preview
background". Adds to 0069 (the colour, the edge, the background) and to 0073 (the line of
subtitles beside Settings' rows). 0077 adds the edge's colour, a seventh word kept.

## What was wrong

It was the example. Both players were told a dim box and a black one apart (mpv half of
black and all of it, a browser the same), and drew them so. The line beside Settings'
rows stood on a plate that went to nearly black where the words are, and half of black
on nearly black is black.

Looking at it in a browser found something else: a line of subtitles that showed already
when the controls came up stayed under them.

## Decision

- **The line stands on a picture of the user's own**: the first that goes across of what
  home shows, a backdrop or an episode's still, taken from what is kept of home's answer
  (0072) and of pictures. Until it is there, and where there is none, the plate there
  was. Subtitles are read on a picture, and that is where a look is to be judged.
- **Three more things to pick**, each a part of `player::SubtitleLook`:
  - **Opacity**, "100%", "75%", "50%": how much of the letters there is. For a dark
    room, where white letters are the brightest thing on the screen.
  - **Weight**, "Regular" or "Bold".
  - **Position**, "Bottom", "Raised", "High": a tenth or a fifth of the picture's
    height kept free under the lines. For a screen that cuts its bottom off, and to
    keep lines out of the black under a picture wider than the screen. It is the same
    thing as keeping clear of the controls (`set_covered_bottom`), and the more of the
    two holds.
- **They are rows where the others are**: in Settings' "Subtitles", in the order colour,
  opacity, weight, edge, background, position, and the same six at the end of the
  player's list of subtitles (`subtitles::Part`), which is the one place Blit has.
  "Opacity" and "Position" go from least to most and stop at their ends in Settings;
  in the player's list every row goes round, as its rows did.
- **Kept as six words** where there were three (`k-subtitles`). Three words, as an
  earlier version kept them, are read as those three with the rest as nobody picked.
- **mpv**: the opacity is the alpha of `sub-color`, the weight `sub-bold`, the position
  `sub-pos`, from the more of what covers the bottom and what was asked. **A browser**:
  `color` as `rgba()` and `font-weight` in the rule for `::cue`, and the position counted
  in lines from the bottom, as keeping clear of the controls is.
- **A line that shows is told its place again.** Chromium did not draw a line that was
  told its place while it showed where it was told, when the controls had just come up
  (seen 2026-12 in a page with no window); told once more it did. So after what covers
  the bottom changes nobody counts as told, and whoever shows is told again when the
  browser tells of the change, once.

## Not done

- **No font to pick.** The families a system has differ, the programs carry one, and a
  browser's line beside the rows could show no other.
- Subtitles that are pictures, and those a file styles itself, stay as they were made
  (0069): none of this reaches them, the position included in a browser.

## How it was checked

mpv says back what it was told, the more of the two heights included (`cargo test -p
player-mpv`). That three kept words are still read, the rows of Settings and of the
player's list, and that the player is told, are tests in `crates/app` and
`crates/blitfin`. In a browser without a window (`web/look.mjs`, Chromium, the test
server): the line beside the rows on a picture, with no box, a dim one and a black one,
which now look as different as they are; bold, half of the letters, and high. Then an
episode with subtitles playing: a black box and a dim one, bold letters and yellow ones
at half, a line a fifth up; and a line that showed when the video was paused, and when
the pointer moved, went above the controls and came down again when they went. Not
tried: mpv's own picture with the new three, on any system.

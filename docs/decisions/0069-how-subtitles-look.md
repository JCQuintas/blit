# 0069: How subtitles look

Status: accepted (2026-12-25); 0076 adds how much of the letters there is, how heavy
they are and how high they stand, 0077 the edge's colour; since 0078 the rows are a list
of their own, "Appearance", from the player's list of subtitles. Asked for as "we need a \"legend/subtitle\" style
menu/setting so we can update size, color, border, etc, the regular options that subtitles
usually use/have". Subtitles could be made bigger and smaller (ADR 0058) and nothing else.
Every player people know lets them pick a colour for the letters, what sets them off from
the picture and what is behind them: white letters vanish on snow, and some read a box
more easily than an outline.

## Decision

- **Three things to pick, after the size**, in the player's list of subtitles, under
  "Look": "Colour" (white, yellow, cyan, green), "Edge" (a dark outline, a shadow, none)
  and "Background" (none, a box that lets half the picture through, a black box). Each is
  a row that says what it stands at; picked, it goes on to the next and round, and left
  and right pick too. The list stays open: what was picked shows under the eyes. A
  controller reaches them as it reaches any row.
- **What nobody picked** is white letters with a dark outline and nothing behind, in both
  players: a browser would by itself put a box behind, so it is told this as well.
- **The same for whatever plays next, and kept between runs**, as the volume is
  (ADR 0062): `app::subtitles`, three words under `subtitles` (`k-subtitles`), in Blit's
  settings too.
- **A player is told a look, not options**: `Player::set_subtitle_look`. mpv takes it as
  `sub-color`, `sub-outline-size`, `sub-shadow-offset`, `sub-border-style` and
  `sub-back-color`; a browser as a rule for `::cue`.

## What it leaves out

- Subtitles that are pictures (a disc's) stay as they were made: nothing draws them anew.
- Text a file styles itself (ASS with its own styles) keeps its look in mpv
  (`sub-ass-override` is left alone): somebody's typesetting is theirs.
- No font, no weight, no place on the screen, no colours of one's own: four colours that
  read on a picture, not a palette.
- A browser draws the outline as shadows on every side, which is what `::cue` allows.

## How it was checked

mpv says back what it was told (`cargo test -p player-mpv`, no window). The list's rows,
that the player is told, and that the look is kept and taken by the next run are tests in
`crates/app`. The rows and a subtitle in a browser without a window (`web/look.mjs`). In
mpv's own picture on Linux, 2026-12-26 (`docs/linux-runs.md`): a line that was white with
a line around it is yellow on a dim box once "Colour", "Edge" and "Background" were each
picked once, and the list says "Yellow", "Shadow", "Dim". The same line on Windows that
day (`docs/windows-runs.md`), where the list itself is under the picture.

# 0058: How big everything is, and the subtitles apart

Status: accepted (2026-12-17). Asked for after the review of every screen (ADR 0057), which
left this open: everything was in fixed points, the text 14 and 12 of them, and nothing was
sized for a screen across a room. Asked for as "a slider with maybe 5 or 6 steps", and "make
sure subtitles are a different setting: if the subtitle setting was changed, leave it at the
chosen size, if not, then size controls it".

## Decision

- **Six steps, to pick from.** Each draws the screens 1, 1.25, 1.5, 2, 2.5 or 3 times as big
  as they were; the first is what there was. It is shown as six bars that rise, lit up to
  the one picked, and each bar takes a click (`app::size::steps`).
- **The subtitles have a step of their own, which is the screen's until it is picked.** Their
  six are 1, 1.15, 1.3, 1.5, 1.75 and 2 times the size a player gives them (a twentieth of
  the picture's height, mpv's and a browser's alike): less steep, since a line of them is
  already sized by the picture. Once picked, the screen's step no longer moves them. "Same
  size as everything else", under the row once they have one, gives it up again.
- **Where it is picked.**
  - Blitfin's list of more (`m`, "More") has a row "Size": left and right make it smaller
    and bigger, enter (and the button that accepts) goes to the next and from the last to
    the first, a click on a bar picks that one. The list stays open.
  - The form to sign in has it in its corner, for whoever cannot read the form:
    `cmd -` and `cmd +` (`ctrl` off macOS and in a browser), a controller's two upper
    buttons, a click on a bar. Not while the on-screen keys are up or a code waits.
  - The player's list of subtitles ends with "Size", the same row, in both programs.
- **Kept** as `k-sizes` among Blitfin's settings (`blitfin.sizes` in a page): the screen's
  step, and after a space the subtitles' if they have one (`3`, `3 1`). Blit keeps nothing
  between runs (ADR 0007, 0016, 0045): it has no step for the screen, and its subtitles'
  lasts as long as it runs.
- **Nothing is drawn bigger than the window has room for.** A step counts for no more than
  the window's width over 640 or its height over 360, whichever is less, and never for
  less than 1: a step picked for a television does not leave a window on a desk with one
  card and half a list. The form to sign in, and any screen while the on-screen keys are
  up, count the height over 520: so much they take. (A window under 640 wide, a phone
  held upright, has a rule of its own since: docs/decisions/0089.)
- **A screen writes no pixels for a length.** It writes `app::size::sized(points)`, which
  grows with the step, and the root of a window calls `app::size::fit` as it draws, which
  sets what the framework's own unit is. Arithmetic on the window's size divides by
  `app::size::times` first and goes on in the lengths the screen was written in. Lines one
  pixel thin stay one pixel.
- **How a player is told**: `Player::set_subtitle_scale`. mpv takes it as `sub-scale`. A
  browser draws subtitles itself, so the page gets a rule for them
  (`video::cue{font-size:calc(5vh*…)}`; none at the first step), and the lines that keep
  subtitles clear of the controls (ADR 0024) are counted in lines as high as that.
- **With it, two things that the bigger steps showed.** A list of choices in Blitfin has no
  more rows than the window has room for, and says how many there are in all when that is fewer. A library's
  top line drops the choice of a first letter under 1040 points of width, as it drops the
  others under 900: "More" has it.

## Decided with it, and left as it was

Asked together with the above, of what the reviews had left open:

- **The libraries stay last at home**, under the shelves of what is new.
- **A click on a film, or enter, plays it at once.** Its page is asked for (`i`, the mark on
  the card). This answers what ADR 0031 left as a question.
- The icon is in ADR 0059.

## Left

- **Subtitles that are pictures are as big as they are** (PGS, DVD): a player scales no
  pictures by this, and those the server draws into a conversion are part of the film's.
- **Subtitles with a look of their own** (ASS) are scaled by mpv as well, by its default of
  `sub-ass-override`; ones laid out for a place in the picture may leave it. Not tried:
  the test media has none.
- **In a browser the size is of the page's height**, which is the picture's only when the
  film is as wide as the window or wider. A film narrower than the window gets the same
  letters.
- **No step is smaller than what there was.**
- **A picture fetched at a smaller step stays as sharp as it was fetched**; what is fetched
  after is asked for as big as it is drawn.
- **Blit has no step for the screen**: nothing of its is kept. Its list of files and its
  player are written in the same lengths, so one would take a place to keep it and a row.
- **The player's window is as big as the film at first** (ADR 0050): a small film in a
  window makes a small window, and there the step counts for little until the window is
  made bigger or fills the screen.

## What was seen

All on 2026-12-17. The page in Chromium without a window unless said, signed in to the test
server; the server's marks the same after each run.

| Run | Result |
|---|---|
| the page 1920 by 1080, `m`, the row "Size", right three times | everything twice as big; the bars lit to the fourth; the line of keys "smaller, bigger", "next size" |
| the page 1280 by 720 at the last step | drawn twice as big, not three times: home, a library (three cards across), the list of more, search, a film's page |
| the page 1280 by 720 at the last step, a library's list of genres | seven rows and "15 in all", over the line of keys |
| the page 1280 by 720, signing in, `ctrl =` five times | the form 1.38 times as big, whole, with who signed in before; the corner's bars lit |
| the same with a controller, the on-screen keys up | the form, all five rows of keys and the line of buttons under them |
| the page, an episode with subtitles on, the screen at the fourth step | the line 1.5 times as big and over the bar of controls |
| the same in Firefox and in WebKit | the same |
| the page: the subtitles' own row, first step, then last | as big as without the rule; then about twice that; "Same size as everything else" under the row |
| the page with a controller: the list of more, down to "Size", right, left, accept | kept `3`, then `4` after accept; left six times `0` |
| the page with a controller while it plays: the list of subtitles, "Size", right twice, accept, then "Same size as everything else" | kept `0 2`, `0 3`, `0`; the line of buttons "smaller, bigger, next size, close" |
| Blitfin on macOS with `k-sizes` of `3`, home, 960 by 540 | drawn 1.5 times as big: so much the window has room for |
| Blitfin on macOS playing an episode with subtitles, without `k-sizes` and with `3` | the line of subtitles half as big again with it |
| `cargo test`: mpv asked for `sub-scale` after it is told 1.5, and 1 | 1.5, and 1 |

One thing found on the way, and mended with it: in Chromium a line of subtitles that was
moved clear of the controls before its time was drawn at the very bottom all the same,
under the bar, until something moved it again while it showed. So each line is told its
place again as it comes (`cuechange`). It was so before this record, at every size.

Not on Linux, and on no television: `docs/qa-checklist.md`.

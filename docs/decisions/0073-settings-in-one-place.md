# 0073: Settings in one place

Status: accepted (2026-12-26). Asked for: "allow configuring the legend size (as well as
any other setting) from global "settings" screen. Find possible settings that the user
might want to use in this kind of programs, like global max bitrate, etc". The legend is
the subtitles. The screen is `app::settings` since 0077, Blit's as well, and a row of
several lists them all there.

Until now what could be set lay where it had first been needed. The list under the face
had a switch for skipping intros and a row of steps for the size of everything
(docs/decisions/0046, 0058). The quality limit, passing sound through, and the subtitles'
size and look were in the player's lists (0042, 0045, 0058, 0069), to be found only
while something played. Nothing said what there was to set.

## What the programs people know do

Looked up on 2026-12-26 in the sources and help pages of Jellyfin's web client, Jellyfin
Desktop, Jellyfin for Android TV, Swiftfin, Findroid, Streamyfin, Infuse, Kodi, Netflix and
IINA. Plex's help pages refused to be read, and what is said of Plex comes from search
summaries of them.

- **What most of them have:** a limit on quality; how far a step back and forward goes; the
  next episode playing by itself; what to do about intros and credits; the audio's and the
  subtitles' language, and when subtitles show; the subtitles' size, colour, edge and
  background; passing surround sound through; a theme and a language for the screens.
- **Where it is on a television:** one column of rows, the value at the row's end or under
  its name. Jellyfin for Android TV slides a narrow panel in and pushes a list for each
  choice; Findroid keeps the rows in the left third and shows the lit row's choices in the
  rest; Kodi and Plex have categories at the left and rows at the right, a switch flipping
  in place and a longer choice opening a list. Netflix has no such screen on a television.
- **The subtitles' look comes with a sample:** Jellyfin's web client and its Android TV
  client both draw a line in the look picked beside or over the rows.
- **What people ask for and seldom get** (by the votes on the projects' public trackers):
  audio and subtitles remembered for each series, a delay for subtitles and for audio, two
  subtitles at once, never converting, a code to lock a user, the size of what is held
  ahead.
- **What Jellyfin keeps on the server for a user** (`UserConfiguration` in the spec that is
  checked in): the languages, when subtitles show, whether the next episode plays by
  itself, and a few more. The quality limit, the theme and the like stay with each client.

## Decision

- **One screen, `crates/blitfin/src/settings.rs`.** "Settings" is a row of the list under
  the face, where "Skip intros and credits" and "Size" were, and those two are rows of the
  screen now. `cmd-,` (`ctrl-,` off macOS) opens it from anywhere at the grid, and on a Mac
  "Settings…" under "Blitfin" in the menu bar does (`app::menu_bar` takes what a program
  puts under its own name), grey wherever the grid is not.
- **Rows in sections, each set where it stands.** The sections' names stand along the
  top, as the bar has the libraries, and one section shows at a time. "Playback": the
  quality limit, skipping intros and credits, playing the next episode, the jump, and
  passing surround sound through. "Subtitles": size, colour, edge, background. "General":
  the size of everything, clearing what is kept, and under them a line that says the
  version and who is signed in to what. At first all the rows stood in one list, a name
  over each of five groups; asked for was "divide the settings into sections please, it
  makes no sense to have the subtitle settings together with everything else". Five
  sections were drawn first, as the groups were, and three of them held one row: a place
  to go to has to be worth going to, so what is about neither playing nor subtitles is
  together, and sound is with playing until there is more of it.
- **From section to section.** A click on a name. `tab` and `shift-tab`, and a
  controller's two upper buttons, from anywhere on the screen, and round: their caps stand
  beside the names while a controller is in use. And up from a section's first row is on
  the names, the line around the one that shows: left and right there go to the section
  beside and no further than the first and the last, and down or picking goes into the
  rows. A list of sections down the side, as a television's own settings have it, was not
  taken: left and right set a row here.
- **No second screen.** Up and down go from row to row. Left and right set the lit row one
  back or one on: a switch off and on, the steps smaller and bigger, a row of several to
  its neighbour, no further than either end where the ends mean least and most (quality,
  the jump) and round where they mean nothing (the subtitles' looks). Picking the row, by
  `enter`, `space`, a click or a controller's accept, sets it to its next, and round. Every
  row has at most six things to be set to, which is what makes that enough; a row with a
  hundred, a language, will need a list.
- **What the lit row does is said beside the rows,** in a column of its own: a name and a
  sentence or two. In the subtitles' section a line of subtitles stands over that, in the
  look and at the size picked. GPUI draws no line around letters, so the outline is the
  same words in black eight times behind them, and the shadow once. The line is written
  half again as big as true to its plate, to be read from across a room, and each step is
  as much bigger than the last as on what plays. Under 960 points of width the column
  goes and the sentence stands under the lit row's name.
- **A change holds at once and is kept at once,** where it was kept before: `k-sizes`,
  `k-subtitles`, `k-max-bitrate`, `k-skip-segments`, `k-audio-passthrough`. Nothing asks
  to be saved, and nothing is undone by leaving.
- **Three things are new.**
  - "Play the next episode" (`k-wait-at-end`, `1` for off). Off, what plays stays at its
    end, on its last picture, and what follows is offered on the card that counted down
    before, with nothing counted: "Play now", "Not now". The session does it
    (`PlaybackSession::set_waits`), by the way a group that says what plays next already
    kept it from going on. A source says whether (`Source::goes_on`).
  - "Jump back and forward" (`k-step-seconds`): 5, 10, 15 or 30 seconds for left and right
    in the player and a controller's ways to move (`Source::step`). Ten is what it was.
  - "Clear what is kept": the pictures and the server's answers on disk
    (docs/decisions/0072). Nothing that was set, and nobody's sign-in.
- **The player's lists stay as they are.** The quality of what plays, the subtitles' size
  and look and passing sound through are still set there too: while watching is when one
  sees what they do.
- **A browser has no "Pass surround sound through":** its player passes nothing through
  (`app::passes_sound`).
- **A scripted run** says `screen=settings section="<name>" setting="<row>" set="<how>"`,
  and `keys=sections` for the last two while the selection is on the names.
- **New settings are rows here,** not rows of the list under the face.

## Not done

What the programs looked at have and these do not, most wanted first. None is hard; each
is its own piece of work, and the first three change what the server is asked.

- **The audio's and the subtitles' language, and when subtitles show.** Jellyfin keeps
  these on the server for the user, so they hold on every device, and the server picks the
  tracks by them already. Setting them here means reading and writing the user's
  configuration, and a list of languages to pick from.
- **Intros, recaps, previews and credits each by itself:** skip, offer, or neither. One
  switch does all of them now (0046).
- **Never converting,** and a limit for away from home apart from the one at home.
- **A delay for subtitles and for audio,** in the player, kept for the series.
- **How fast things play unasked.** The player has the speed for what plays (0063).
- **Going a few seconds back when something is resumed.**
- **"Still watching?"** after some episodes played with nobody touching anything.
- **Decoding by the graphics card on or off,** and the display's rate following the film's.
- **Which of a controller's two lower buttons accepts.** `BLIT_PAD_ACCEPT` says it for a
  run; none of the programs looked at lets it be set, so it was left there.
- **A theme and a language for the screens.** There is one of each.
- **Playing the next episode is this device's choice,** not the user's on the server, where
  Jellyfin's own clients keep theirs: a television and a telephone may want it differently,
  and nothing had to be written to the server for it.
- **Blit has no such screen.** It keeps the volume and the subtitles' look and nothing
  else, and its player's lists set both.

## Tried

- `cargo test`: the session stays at an item's end and plays the next when asked
  (`what_plays_stays_at_its_end_where_nothing_goes_on_by_itself`); the player offers what
  follows with nothing counted, and steps as far as its source says
  (`what_follows_waits_to_be_asked_for_where_nothing_goes_on_by_itself`); the rows, their
  sections, and where up and down go from the first row and from the names
  (`settings::tests`).
- The page in a browser without a window, signed in to the test server: the screen opened
  from the list under the face by keys and by a pretend controller's buttons; every kind of
  row set by left, right and `enter`, and by a click in a window 760 points wide; the line
  of subtitles in three looks and two sizes; the size of everything raised with the lit row
  staying in view; "Clear what is kept"; what the keys do, asked for; the way back.
- There too, "Play the next episode" off and an episode of twenty seconds played to its
  end: it stayed, with "Next", the name of what follows, "Play now" and "Not now". That run
  found the card missing, the browser's player saying a moment more than the length: the
  card no longer takes that for nothing left to offer.
- Outside a browser, against the test server with folders of its own
  (`answers_are_kept_for_the_next_run_and_forgotten_at_signing_out`): "Clear what is kept"
  left neither an answer nor a picture on disk, and the user signed in.
- The sections, there too: each shown by a click on its name, by `tab`, by a pretend
  controller's upper buttons and round, and from the names by left and right, the line
  around the one that shows; the line of subtitles beside all four rows of theirs; a
  window 760 points wide.
- Not tried: the programs in a window of their own, on any system; the menu bar's entry;
  a real controller; a television.

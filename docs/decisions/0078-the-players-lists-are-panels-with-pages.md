# 0078: The player's lists are panels with pages, and a track goes by its language

Status: accepted (2026-12-26), and changed the same day after the owner tried it (the
last section says how). Asked for with a picture of Blitfin's list of subtitles:
"blit also needs a picture behind its subtitle preview. both blit/blitfin need improve
menus in the view mode. Specially the subtitle one as in the picture, but also the other
ones. Also "small, above other windows" doesn't make a lot of sense".

## What was wrong

- **A list took a third of the window, top to bottom** (0068's sheet, 352 points wide),
  whatever it had: three rows of audio stood in a column as high as the window, and the
  heading, the controls and the seek bar were pushed into what was left. Opening a list
  moved everything on the screen.
- **A track was named by whatever the file or the server said of it.** In the picture:
  "1 (English)", "1 (Spanish)", "1", "3", and "Arabic - SUBRIP - External (Arabic)". The
  first are titles somebody wrote into the file as numbers, with the language after them
  in brackets; the last is the server's own line for a file of subtitles, which has the
  language in it already, so it was said twice, with the format in capitals between.
- **Every list was one long list.** The subtitles' had the tracks, then a line, then how
  big they are, then seven rows of how they look: with a dozen tracks the look was far
  below the window's edge, and the last row was cut by it. The options had the qualities
  one by one, then the speed as a row of steps, then the rest.
- **"Small, above other windows"** said how it is done, not what it is.
- **Blit's line of subtitles in its Settings stood on nothing** (0077 left it so: Blit
  has no picture of the user's own).

## Decided

- **A list is a panel over the controls' right end**, the panel every other list in the
  programs is (0068): 340 points wide, 16 from the window's right edge, its lower edge on
  the controls' upper one. It is as high as its rows and no higher than the window has
  room for over the controls; what does not fit scrolls, under the list's name, which
  stays. The picture, the heading and the controls stay where they are and as wide as
  they were: nothing gives way. It is what the players people know do: a list over the
  button that opened it, one at a time. In a window too low to leave 200 points over the
  controls (the picture in picture) the list covers them instead, within the window.
  The button whose list is open is lit, also while a page of that list shows, and says
  nothing to the pointer meanwhile: its tip stood on the list.
- **A track goes by its language**, and what tells it from another of that language is
  said small under the name, with a dot between: its title if it has one that is not the
  language, "Forced", "SDH", for sound how many channels ("Stereo", "5.1"), the format by
  the name people have for it ("SRT", "PGS", "Dolby Digital"; one not known as the file
  has it, in capitals), "External" for a file beside the video. A track with no language
  goes by its title, and with neither it is "Unknown language". A player says of a
  track what its file does (`player::TrackNotes`: forced, for who does not hear, from a
  file beside, channels; mpv knows all four, a browser's none). The row for none is "Off".
  - What the server names (the audio of a conversion, subtitles it draws into the
    picture) is its own line, "English - AAC - Stereo - Default": the language goes out
    in front, the rest follows small, a format by its common name, and "Default" is left
    out, which says what the file would play and not what plays (`app::tracks::told`).
    Subtitles the server draws say "In the picture" last.
  - `jellyfin::SubtitleFile::title` is the title the subtitles came with and no longer
    falls back to the server's line: without one it is "Forced", "SDH", both, or
    nothing. The language is said by itself and the format by the player that reads it.
  - What is said on the picture when a key goes to the next track is the name, and the
    title in brackets where there is one: "Portuguese (Commentary)".
- **A row that leads to a list of its own**, a small arrow at its end, where a list had
  parts that are not one thing to pick from:
  - A list of tracks has the tracks and nothing else: "Off" and the subtitles, or the
    audio.
  - Options is everything there is to set about what plays: "Quality", which says the
    one in use and leads to them all, with how what plays is delivered said over them;
    "Speed", which says how fast and leads to the seven speeds, a tick at the one it
    plays at (`left` and `right` on the row still step without the list); "Subtitle
    appearance", which leads to how big they are and the seven rows of how they look,
    working as they did (each goes on to its next when picked, `left` and `right`
    step); the switch "Pass sound through to a receiver", where the player can (0045);
    "Picture in picture"; "Watching together" while in a group; "Keyboard shortcuts".
    They open on their first row, whatever switch is on in them, and the switch for
    the sound stays to be looked at when flipped.
  - A list got to that way has the way back before its name, to click. `escape`, a
    controller's back and that sign go back to the list it was got to from, with the
    selection on the row that led there; from a first list they close it. A click
    beside the list closes whatever is open.
- **"Picture in picture"** is the row's name. It is what people call a small picture that
  stays above everything while they do something else, and what the systems call theirs.
  Ours is the program's own window made small and kept above (0050), not the system's:
  the name is for what it does. QuickTime's and VLC's "Float on top" was the other name
  looked at; it says only half, theirs keep their size. `t` still does it.
- **The programs carry a picture for the line of subtitles to stand on**
  (`crates/app/pictures/sample.jpg`, 24 KB, 800 by 450): made up, drawn by the design
  page's own code (`design/art.js`, "Kilometer Zero"), a bright sky over a dark road
  with a white line down it, so both dark and light are behind the words. Blit shows the
  line on it. Blitfin shows it until the user's own picture has come, and where the
  server has none.

## Changed after it was tried

The owner ran both programs on the first form of this and said two things.

- "why are subtitles still displaying things like "1"? What is that? why subtitle names
  have numbers?" They were the tracks' own titles. A file's maker had counted its
  subtitles, language by language, and written the count in as each one's title (or a
  server read it out of a file's name, `Film.2.en.srt`); the first form said the title
  small under the language, and as the name where a track said no language. Now:
  - **A title that is only a number is no title** (`app::tracks`): it is said nowhere.
  - **Two rows that would read the same are counted**, the second on: "English",
    "English 2". That is the one thing the numbers were good for, said so that it can
    be read. What is said on the picture for the track that is on says the same.
  - **A track with no language and no title is "Unknown language"**, not "Track 4".
  - **mpv's stand-in for a title is dropped** (`player-mpv`). mpv calls a file of
    subtitles that has no title by the file's name, an address's last part included:
    once the server's whole line was no longer handed to it as the title (above), every
    such file of Blitfin's would have read "Stream.srt". Found by asking mpv itself,
    and tested with it.
- "on a big list, we have to scroll throguh all subtitles to go to appearance", with two
  ways out offered: a first list of two rows, one to the subtitles and one to how they
  look, or the look somewhere else. **The second was taken**: "Subtitle appearance" is a
  row of the options, three from their button however many subtitles a file has, and the
  subtitles' list is one press from its button as before. The first would have put a
  press more before the thing the list is opened for nearly every time. The switch for
  sound passed through went the same way out of the audio's list, which with it gone is
  offered only where there is more than one track to pick from.
- "the toggle's untoggled bg is the same color as the selected menu row". **A switch that
  is off** was the grey of a row under the selection, so on that row only its knob
  showed. It is the grey of a strong line now (`theme::LINE_STRONG`) with a white knob,
  which no row is, in every list and in Settings.

## Not done

- **The system's own picture in picture.** A Mac has one for a video layer and a browser
  for a video element; neither takes a window drawn as ours is, with the controls in it.
- **A button on the bar for picture in picture.** Players that have the system's put one
  there. Ours is not available everywhere (macOS and Windows; not on Linux, 0050), and
  the bar's right end has four signs already. It is a row and a key.
- **Preferred languages**, so that a list opens with the user's own first: asked of the
  user before, not answered yet.
- **Names for languages in the user's language.** They are in English, as everything is.

## How it was checked

- `cargo test`: the player's lists by keys, by a controller and by the pointer (the list
  inside the window and over the controls with sixty tracks; pages opened by `enter`,
  by a click and by a controller, back by
  `escape`, by the controller and by the sign, the selection on the row that led there);
  how a track is named, with and without a language, a title, marks and a format, a
  file whose titles are numbers, rows that read the same; a server's line taken apart;
  a subtitle file's title from the server's marks; mpv itself given a file of subtitles
  with no title.
- The design page (`design/`, "The player": "Subtitles", "Options", "Options · quality",
  "Options · speed", "Options · subtitle appearance", "Audio", "Watching together"), in a
  browser without a window.
- Blitfin as a page in a browser without a window, against the test server, an episode
  with two languages of sound and four of subtitles: each list and each page opened by
  its button and by the keys, back from a page, the pictures looked at.
- `node web/smoke.mjs` and `node web/together.mjs` against the test server, and the live
  tests of the client and of watching together. One of the first failed until
  `spikes/fixtures/reset_marks.py` was mended: the server keeps the subtitles an item was
  played with from a report of progress, and the script reported a start and a stop
  only, so a run that left subtitles on stayed kept. It reports progress between now.
- **Not tried**: either program's own window, where mpv says a track's channels and
  marks (the browser's player says none, so there the detail is the format the server
  names only); a real controller; a file with a dozen subtitle tracks, as in the
  picture this began with; Blit's Settings with the picture, in its window.

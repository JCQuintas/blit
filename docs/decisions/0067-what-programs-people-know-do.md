# 0067: What the programs people know do

Status: accepted (2026-12-25). The owner tried Blit by hand and found the screens "still
quite cluttered": better patterns were to be found before going on, the list of files at
the start could "defer to a system selector and/or allow drag/drop", and a video that ends
"should just stay there". So what such programs do was looked up before anything was
drawn: Apple's guidelines (file management, drag and drop, the menu bar, toolbars, playing
video, game controls), GNOME's (placeholders, keyboard), Microsoft's (keyboard
accelerators, gamepad and remote, designing for television), and what mpv, IINA, GNOME's
player, YouTube and Plex have, from their own manuals, sources and help pages. This
overrides ADR 0053 on what Blit starts with, ADR 0057 on the line of keys, and the first
of PRODUCT.md's principles as it was worded.

## What was found

- **With nothing to play**: one thing said, one button, and the whole window takes what is
  dropped on it (GNOME's player: "Drag and drop videos here", "Open…"; mpv: "Drop files or
  URLs to play here"). The file is picked in the system's own dialog: "use the default file
  browser unless you have an important reason to create a custom one" (Apple). A list of
  the program's own is what a controller gets, which cannot work that dialog (Kodi,
  RetroArch).
- **A file that ends** stays, on its last picture (IINA by default; mpv with `keep-open`).
  In a library, what ends leads to what is next, or back to where it was picked.
- **What the keys do** is said in menus, where the pointer rests on a thing, and in one
  place that lists them all, opened with `?` (YouTube, GitHub, mpv, GNOME). Nobody
  recommends a line of them standing on the screen, and Microsoft says the opposite:
  accelerators "are not typically described directly in the UI".
- **A controller's buttons** have meanings everybody knows (one accepts, one goes back), so
  few need saying, in the controller's own letters, and none of a keyboard's beside them.
- **Over a picture** stand the bar and the name, both going away with it. Nothing says
  "playing". What is waited for is a sign that turns.
- **Above a library**: little. One thing to press for what narrows it, one for its order,
  and a list of more for the rest (Plex; Apple: "choose items deliberately to avoid
  overcrowding").

## Decision

- **Blit starts with its mark, what the place is for, how, and a button**, as an empty
  place is made in the guidelines found (GNOME's page for it, Apple's
  `ContentUnavailableView`: a picture, a name, a line, a button): the mark of its icon,
  drawn from blocks in the colours the theme now has for it (`theme::MARK`), "Play a
  video", "Drop a file or a folder here, or open one.", and "Open…", which shows the
  system's dialog (`App::prompt_for_paths`). So does `cmd-o` (`ctrl-o` off macOS) from
  anywhere in the program, and "Open…" in the "File" menu on a Mac. While a file is held
  over the window a dashed line stands around all of it and the name says "Drop to play":
  a place to drop on shows itself when there is something to drop, as the system's own
  do, and is not drawn before. To somebody at a controller the line says "Pick one from
  your folders." and the button "Browse…", with their button on it: it opens the list of
  files ADR 0053 made, where films usually are. That list is also what a folder gets,
  given on the command line or dropped, and what there is where the system has no dialog
  to show. A window too low for all of it leaves out the mark. (The owner asked for the
  first form of this, a line and a button alone, to have "some graphics" and to say
  better what it is, shortly.)
- **Leaving the player goes back to where what played was picked**: the list if there,
  the line and the button otherwise.
- **What ends stays.** mpv is told to keep the last picture (`keep-open`, and not to pause
  for it: what is played next plays). It then says that the end was reached in a property
  and not as the end of a file, which `player-mpv` says on as the end of a file, with where
  it ended. Blit no longer leaves the player then: it shows the last picture, the bar, and
  "play again" where "pause" was. Blitfin goes on as before, to what is next or back to
  where the item was picked: there it is a library's way.
- **No line of keys stands on a screen.** `legend::line` is there for somebody at a
  controller, unasked, and for somebody at the keys when they ask: `?` on every screen that
  is not typed into, "Keyboard shortcuts" in the player's list of options and in Blitfin's
  list of more, and in the "Help" menu on a Mac. Asked for, the line ends with how to put
  it away. A key is otherwise said where the pointer rests on the thing it does, as before.
  Pressing any key no longer puts the line over the picture.
- **A key's name is not written on a button.** The form to sign in had five of them. A
  controller's button is, while one is in use (`legend::press`): there is nowhere else for
  it. The form's corner says how big things are drawn only to somebody at a controller;
  `cmd--` and `cmd-=` go on doing it, unsaid, as they do in a browser.
- **A controller's line is short**: in the player three (subtitles, audio, options) of
  nine, in a list none, in a library no "back". What accepts and what goes back is not
  said. Every button does what it did.
- **Nothing says "playing"** beside the name of what plays, nor "paused", "loading" or
  "over". What nothing else shows stays said there: that the server converts it, that the
  sound is passed through, a speed that is not its own.
- **Above a library: "Filter" and "Sort"**, plain, where five boxed choices stood. "Filter"
  opens a list of what narrows the library (its genre, its year, which items show), each
  row leading to the list of that, and a first row that takes all of it away; it says by
  what the library is narrowed, lit, while it is. "Sort" says the order where that is not
  by name. The list of more has those two rows for the four it had. The keys for each
  (`g`, `y`, `u`, `o`, `j`) are as before.
- **A menu bar** on a Mac (`app::menu_bar`): the program's menu with "Quit", "File" with
  "Open…" in Blit, "Window" with "Close", "Help" with "Keyboard Shortcuts". `cmd-q` and
  `cmd-w` (`ctrl-q`, `ctrl-w` on Linux) are bound: neither did anything before.
- **Found on the way**: the list of more, opened before a library's cards had come, did for
  each row what the row under it said once they had come ("Sign out" switched the user).
  It now keeps what its rows do from when it was opened.
- **A click on the picture did nothing on a Mac**, nor did the wheel there, nor did
  moving the pointer bring the controls: the picture is a view of the system's inside the
  window (`gpui::NativeView`), which keeps the pointer from whatever is behind it, and
  what heard the pointer was the element everything is in. An element in front of the
  picture, all over it, hears it now. Tried both ways with a scripted run's `click:`:
  behind the picture a click does not pause, in front it does. The tests never showed
  it: their window has no such view.
- **Closing the window by its own button said an error** on a Mac, every time: "handling
  active status change for window …: window not found". GPUI tells a window that the
  system closed, afterwards, that it is no longer in front, and has by then let go of it:
  `MacWindow::drop` takes away the callback for whether the window shows, with a comment
  that says why, and not the one for whether it is in front. Nothing went wrong by it but
  the line. On a Mac the program now answers the system's question whether the window may
  close by removing the window itself and saying no: one the program removes is cut off
  from the system's window first and told nothing. `close` in a scripted run asks the
  system to close the window there, as the button does; it removed the window before,
  and so never showed this. With it: the error three times of three before, none after,
  nor while something plays. GPUI's own is not changed, and nobody there was told: that
  takes a person (its rules, and the owner's).

## Checked

Scripted runs on macOS: Blit started with nothing says `screen=welcome`; `enter` there asks
(`asked=true`; a scripted run shows no dialog, `BLIT_PICK=<file>` says what would have been
picked); `pad:accept` gives the list; a picked two-second file plays to its end and stays
(`status=Idle`, at 1.92 s, the last picture in the window); `space` then plays it again;
`escape` goes back to the line and the button, and from a file picked in the list back to
the list, on it. Pictures of each screen without a line of keys, with one after `?`, and
with a controller's. A library narrowed to a genre through "Filter" (12 of 120) and back
through its first row. The tests of `app`, `blit`, `blitfin` and the players pass.

A file held over the window and dropped, in scripted runs (`hold:`, `drop:`, which put in
what GPUI makes of the system's telling it so): the dashed line and "Drop to play" in a
picture, a file dropped playing to its end, a folder dropped listed, a file dropped while
another plays played.

Not seen: the system's dialog itself, the menu bar, and a file really dragged from another
program: a scripted run does none of them. Linux and Windows not at all. The page in a
browser was not looked at again.

## Left

- Files played lately, and an address to paste: IINA and VLC have both at the start. Blit
  keeps nothing but how loud it plays (ADR 0062).
- A place that lists all the keys at once, in a sheet of its own. What `?` shows is the
  line that stood there before.
- The list of filters opens at the far end of the line, as every list does, not under the
  word that opened it.
- "Keyboard shortcuts" is a row for somebody at a controller too, to whom it shows
  nothing while the controller is in use. (Not where there are no keys at all, a phone
  or a television: ADR 0085.)
- Bigger from the start on a television (ADR 0066, left there too): the guidelines found
  ask for text of about 26 to 30 pixels at 1080p.

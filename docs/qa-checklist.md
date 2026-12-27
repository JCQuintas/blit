# What to try by hand

The scripted runs press keys through GPUI and read what the programs print. They do not click,
do not type on a real keyboard, do not listen, and only ran on macOS and on Linux under
headless sway. This list is what that leaves: things a person has to do once per platform
before a release. Each line says what to do and what should happen; the decision record in
brackets has the background.

Start the test server as `CLAUDE.md` says, or use a real one.

## Signing in (0019, 0028, 0038, 0039, 0040)

- [ ] Start `blitfin` with nothing known: the form shows. **Type** an address, a name and a
  password on the keyboard. Every character arrives, also ones that need shift or a dead key.
- [ ] Paste an address with the platform's paste key.
- [ ] Click each field and the "Sign in" button.
- [ ] In a field (0064): the pointer is the one of a place to type. Left, right, home and
  end move the caret, with option (control off macOS) by words; with shift they select, and
  so does the pointer held down, twice on a word, three times anywhere. Cut, copy, paste,
  select all. Type a letter with a dead key (´ then e) and, where there is one, with an
  input method: it is underlined until it is done. An address longer than the field moves
  under it.
- [ ] The password is dots; "Show", `cmd-e` (`ctrl-e`) and a controller's small left button
  show it, and copying from it copies nothing while it is dots. Sent off, the button says
  "Signing in…" and the next password is dots again.
- [ ] A wrong password says so and leaves the address and the name.
- [ ] Quit and start again: home shows without the form.
- [ ] Without `BLITFIN_SECRETS=file`: the token is in the system's keychain (Keychain Access on
  macOS, Seahorse or KWallet on Linux), and a second start reads it without asking, or asks
  once and then no more.
- [ ] The face at the top right of home, then "Sign out", by click: it asks in the middle
  of the window, "Stay signed in" lit. That one
  stays; "Sign out" brings the form back, and the next start shows the form too. (0057)
- [ ] With only the address filled in, click "Or with a code…" (or shift-enter, or Y on a
  controller): a code shows. In Jellyfin's own web client, signed in, under the user's
  settings, Quick Connect: type it. Blitfin is in as that user within a couple of seconds,
  and stays in at the next start. (0038)
- [ ] An address nothing answers at (a machine that is switched off), with a name and
  password and then with a code: "Signing in…" for 15 seconds and no longer, then "No
  server answered at …" by the address. On a phone too, where it used to take minutes.
  (0028, "A server that does not answer")
- [ ] Ask for a code and press escape: the form is back. Ask for one and leave it for a
  quarter of an hour: does the form say that it was not let in in time? On a server with
  Quick Connect switched off (Dashboard, General): does it say that there are no codes?
- [ ] On a network with a real Jellyfin server (not one in a container without its
  published address set): start `blitfin` with nothing known. Within two seconds "Found on
  this network:" shows the server by its name, lit. Click it, or press enter, or A on a
  controller: its address is in the field and is one that works. With two servers, both
  show, and left and right go between them. (0039)
- [ ] On macOS, does the system ask whether the terminal may find devices on the local
  network, and are no servers offered when that is refused?
- [ ] With a controller and nothing else: Y on the server found, the code typed on a
  phone, and home shows.
- [ ] Two users: sign in as one, "Switch user" at home (ctrl-shift-s, or in the list that
  the face at the top right, `m` and the controller's start button open), sign in as another. "Switch user" again: the first
  is offered and lit; enter, A, or a click is home as them, with their own "Continue
  watching". Quit and start: the one used last. (0040)
- [ ] Two servers: the same, and each is offered with its own name.
- [ ] Sign one of two users out: the other is offered on the form, and the next start goes
  in as them. Is that what is wanted on a machine that is shared?
- [ ] A server behind `https://`: signing in works, and so does remote control (0022), which
  opens a secure socket of its own.

## Browsing (0021, 0023, 0026, 0027, 0029, 0031, 0034, 0036, 0037)

- [ ] Home shows "Continue watching" and "Next up" when there is something for them, and the
  libraries. Pictures appear, blurred first on a slow connection.
- [ ] Click a library, a series, a season, an episode. Click the back arrow.
- [ ] Scroll a library with more items than fit, with the wheel and with the arrow keys; the
  selection stays in view. In a library of thousands, memory stays level while scrolling.
- [ ] `w` and `f` on a card put the check and the heart on it, and Jellyfin's own web client
  shows the same.
- [ ] Resize the window: the grid reflows, pictures stay sharp.
- [ ] Press `/` and type part of a name on the keyboard: results come as the typing pauses.
  Escape leaves the search.
- [ ] In the search (0064): left and right move the caret and no card is lit; down or enter
  light the first card, and from there the arrows go over the cards and enter opens. Up
  from the first row is the field again, and so is typing a letter. Click into the field,
  drag over its text. Backspace with nothing left leaves the search.
- [ ] On something half-watched, enter goes on from there and shift-enter starts it over.
- [ ] Play an episode from "Next up" on home and let it end: the next one follows. Play the
  last episode of a season: the first of the next season follows.
- [ ] In a library, `o` or a click on the order at the top right changes the order; it is the
  same after closing and starting again. On a real library: do "latest release first" and
  "best rated first" look right?
- [ ] In a library, `u` or a click on "everything" at the top right shows only what is
  unwatched, then only the favourites, then everything again. Mark something in Jellyfin's
  own web client and look again: it is there, or gone, at once.
- [ ] In a library, `g` or a click on "any genre" at the top right opens a list of its
  genres; `y` or "any year" one of its years. Arrows and enter pick, escape closes (seen in a
  window). A click on a row picks: never tried. The first row shows everything again. Pick a genre and a year
  together, and with "unwatched".
- [ ] Narrow a library down by genre or year, quit, start again and open it: narrowed down
  as it was, and the top right says by what. Another library is as it was left too. (0034;
  read from scripted runs, never seen)
- [ ] In a real library with dozens of genres and years: the list scrolls with the arrows and
  the wheel, and the row the keys are on stays in view.
- [ ] In a library ordered by name, `j` then a letter, or a click on "A–Z" and on a letter,
  goes to the first name at or after it: the card is selected and in view. A name behind
  "The" is under its next word. With another order there is no "A–Z".
- [ ] `home` and `end` go to the first and the last card, and the grid scrolls there.
- [ ] `i` on a card, or the other mouse button, shows a page about it: plot, people, "more
  like this". Enter there plays it; escape goes back. With a real film: is a long plot or a
  long cast readable?
- [ ] On that page, under "Cast and crew": a card for each of the first twelve people, with
  a picture where the server has one (never seen: the test server has none), the name and
  the part. Click one, or move onto it and press enter: what that person is in, movies and
  series from every library. Back returns to the page, on that card. (0036)
- [ ] At home, Playlists, then "Spike Mix": an episode, the long clip and the 4K movie, in
  that order. Play the episode: when it ends the long clip follows, and N and P go along
  the playlist. With a real playlist of more than a hundred: does it scroll, and does what
  follows still follow? (0037)
- [ ] At home, Collections, then "Spike Pair": its two movies. One plays alone. (0037)

## Playing (0013, 0017, 0018, 0024, 0025, 0030, 0032, 0033, 0041, 0042, 0045, 0046, 0049, 0050)

- [ ] On an episode with audio in two languages, pick the other one, and subtitles. Leave,
  and play another episode of that series from the grid: it starts in that language with
  those subtitles, and it sounds like it. Quit and start again: still so. A movie, and an
  episode of another series, start as the server has them. (0041)
- [ ] Pick "none" for the subtitles of a series whose episodes the server gives subtitles:
  the next episode has none.
- [ ] Turn the quality down until the list of options says "converted by the server"
  beside "Quality", on something
  with audio in two languages. The audio list still has both; pick the other: after a
  moment it goes on from where it was, and it sounds like the other language. Turn the
  quality back up: still that language. (0042)
- [ ] Play something as it is, pick the other audio, then turn the quality down until it
  is converted: still the audio picked. (0042; not tried by script)
- [ ] **With a real disc's rip**: something with a Blu-ray's own subtitles (PGS), as it is
  and with the quality turned down until it is converted. They show either way, in the
  right place and at the right time, with their colours and fades, and move above the
  controls; forced captions alone, where the disc has such. (0049; only pictures written
  for the test were ever played)
- [ ] The same with a DVD's subtitles (VobSub). Converted, their row says "(in the
  picture)", picking it takes a moment, and they are part of the picture: under the
  controls when these show. Pick others, and none: gone after a moment. Does the wait
  feel acceptable, and should something say that it is the server's doing? (0049)
- [ ] **With a receiver or a sound bar** on HDMI or an optical link: play something with
  Dolby Digital or DTS sound, open the audio list (`shift-a`, north on a controller) and
  pick "Pass through to a receiver". The title says "sound passed through", the receiver
  names the format, and there is sound; the picture stays in step. Pick it again: decoded
  here, sound still. Something with other sound (AAC): sound as ever, switch on or off.
  In Blitfin, quit and start: still on. (0045; no receiver was ever connected)
- [ ] The same without a receiver, on the machine's own speakers: switched on, there is
  still sound, and the title does not say it is passed through. (0045)
- [ ] **On a server with a plugin that finds intros and credits** (none was ever tried):
  play an episode with an intro. "Skip intro" shows while it plays, bottom right; click
  it, or `enter`, or accept on a controller: the episode goes on right after the intro.
  At the credits "Skip credits" shows, and skipping them starts the next episode. (0046)
- [ ] At the grid, open the list of things to do (`m`, the face at the top right, start on a controller),
  pick "Settings", and there "Skip intros and credits", its switch off. The switch goes on. The next
  episode leaves its intro behind unasked; go back into it: it plays, and the card offers.
  Quit and start: still so. Pick the row again: off, and the card again. (0046, 0057, 0073)
- [ ] Without such a server the stand-in does: `spikes/fixtures/segments_proxy.py`, as its
  first lines say. (0046)

- [ ] Sound comes out, in step with the picture.
- [ ] Click the picture: pause. Double click: full screen and back.
- [ ] **macOS**: `t` makes the window small (seen in pictures) and it stays above the
  windows of other programs, also after clicking into one of those (never seen); `t` again
  puts it back at the size it had. The same from the last row of the list of options, by the pointer and
  by a controller (the small left button, down to the end, A). In Blit that list has this
  row and the speed. (0050, 0063)
- [ ] In the small window, and in any dragged narrower than 560 points, the bar has pause,
  the seek bar, the list of options and full screen only, and a list stays within the window
  and scrolls (seen in pictures). With a whole season queued: do the two buttons for the
  one before and after leave the seek bar enough room? Does a long list scroll with the
  wheel? Do the buttons come and go without a jump as the window is dragged? (0050)
- [ ] Small, then `f`: full screen, and out of it the window is as big as before it was
  made small. In full screen `t` does nothing and the list has no such row. `f` and `t`
  one right after the other: does the window end up in a state it can be got out of? (0050)
- [ ] Click and drag on the seek bar; let go outside the bar.
- [ ] Point at the seek bar without pressing: the time there is said above the pointer, also
  near both ends of the bar, and goes away when the pointer leaves.
- [ ] The same on something from a library that makes small pictures (Jellyfin: "trickplay"
  in the library's settings): the picture of that moment shows above the time, follows the
  pointer, and matches what plays after a click there. On macOS this was never seen in a
  window: the screen was locked when it was built.
- [ ] Sweep the pointer along the bar of something long (more than 17 minutes, so more than
  one sheet of pictures): pictures keep coming, without a pause worth noticing.
- [ ] Drag on the bar and leave it upwards while holding: the picture stays with the pointer.
- [ ] Leave the pointer still on the picture: the controls go away after three seconds, and
  the pointer with them; both come back when it moves (docs/decisions/0062). Nobody has
  seen this: a scripted run has no pointer of the system's and keeps its controls up. Try
  it in a window and in full screen, and with the pointer over another program's window
  while this one plays: there it must stay.
- [ ] Leave the pointer still on the control bar: the bar stays, for as long as the pointer
  is there. Move it off the window through the bar's lower edge: the bar goes after three
  seconds (on Windows at once).
- [ ] The pointer is a hand over the seek bar and over the volume's line, and over every
  button of the bar.
- [ ] Drag along the volume's line: the sound follows while dragging, also with the pointer
  off the line. Drag it to nothing and press the button beside it: the volume is back where
  the drag began.
- [ ] Turn a wheel over the picture and over the bar: pushed away is louder, a notch a
  step. On a Mac with "natural scrolling" on and with it off: the same way both times. On
  a trackpad: two fingers pushed away is louder. Elsewhere, with a desktop that turns the
  wheel around, it goes the other way: nothing says so there (docs/decisions/0062).
- [ ] With the sound off, turn it up (key, wheel or line): the sound is on. Turn it down
  with the sound off: it stays off.
- [ ] Turn the volume down, quit and start again, in each program: it plays as loud as it
  was left. Mute, quit and start again: it starts with the sound on.
- [ ] `]` three times: it plays faster each time, the voices stay at their pitch, and
  "1.75×" is said on the picture and after the name. `[` back to 1. The same from "Speed"
  in the list of options, by the pointer and by a controller (left and right on the row).
  With sound passed through to a receiver: what happens? (docs/decisions/0063; never
  tried.)
- [ ] The two buttons beside pause step ten seconds back and forward.
- [ ] Give Blit a file and let it play to its end: the name says "over", the button is an
  arrow that turns back, and space, a click on the picture and the button play it again.
- [ ] Play something from a server and stop the server: what went wrong is said with a
  button "Try again". Start the server and press it: it goes on from where it was.
- [ ] Start something that takes a while to come (a conversion, a slow network): a sign
  turns in the middle of the picture until it plays, and again whenever it waits for more.
- [ ] In the small window (`t`), turn the volume by the keys and by a wheel: how loud is
  said in the middle of the picture for a moment, clear of everything else.
- [ ] Play something with a very long name: it is cut short with three dots and "playing"
  is still said after it, in a window as narrow as it gets too.
- [ ] Open a list (subtitles, quality; in Blitfin genre, year, the things to do), move with
  the keys and rest the pointer on another row: the ring says where the keys are, the
  shade where the pointer is. Is the ring easy enough to see, over a bright picture too?
  (0051)
- [ ] With a controller: the card of what is next and the card for skipping name its
  buttons, as that controller has them printed. (0051; the card for skipping was not seen)
- [ ] Click the audio and subtitle buttons on a file with several tracks and pick from the
  lists. Subtitles show.
- [ ] In the subtitle list, under "Look": pick another colour, "Shadow" and "None" for the
  edge, "Dim" and "Black" for the background. The subtitles on screen change each time
  and the list stays. Quit and start again: still so, in Blit and in Blitfin.
- [ ] There too: "Opacity" at "50%" (the picture shows through the letters), "Weight" at
  "Bold", "Position" at "Raised" and "High" (the lines stand a tenth and a fifth of the
  picture up, and no lower when the controls come). In mpv's own picture, which was not
  tried with these three. (0076)
- [ ] In a browser: move the pointer while a line of subtitles shows. The line goes
  above the controls at once, and comes down when they go. (0076)
- [ ] In Blitfin, click the quality button while something plays and pick a low limit: the
  picture comes back within a few seconds where it was, the list says "converted by the
  server" beside "Quality" when opened again, and the next thing played comes in the
  same quality. Quit and start again: still that quality. Pick "Original" again.
- [ ] In Blitfin, open a series' page: its button names the episode that comes next and
  plays it, headed by the series with the episode beneath; back on the page, its seasons
  are a row under the button, and a season's page has its episodes so. Seen to its end,
  the series' button says "Seasons". (0068)
- [ ] On a movie's page, press down past the last row: "About" comes into view, with who
  directed it, the studio, "4K" or "1080p" (and "HDR10" on such a file) and the
  languages of its sound and subtitles. Its people are round, with a picture where the
  server has one. At home, rest on a card: its rating and genres join the year. (0068)
- [ ] Search for part of a name that movies, a series and episodes have: each kind is a
  row under its name, episodes as wide pictures; `down` from the field goes to the first
  row and `up` from it back. Click the cross in the field: it is empty, and typing goes
  on. (0068)
- [ ] At home, go along a row: the picture at the top changes into the next without a
  dark moment between, and the words come in with it. Hold the key: nothing flickers.
  (0068; a picture of one moment showed the two blended, which is all a script sees)
- [ ] Watch half of a film and one episode of a series, then go home. Click the film in
  "Continue watching" and the episode in "Next up": each plays at once, and the sign at
  the card's corner leads to its page. Click a card under "Latest in …", a film in the
  Movies library, a series in Shows and anything a search found: each opens its page,
  the series' with its seasons in a row and a button that plays the next episode. The
  same with `enter` and with a controller. (0070)
- [ ] Scroll home and a page: a row's name stands nearer to its own cards than to the
  row above it. (0070)
- [ ] Open a film's page and a show's page from home and from a search: the bar has the
  library lit that the film or the show is in, also with two libraries of films. (0070)
- [ ] In Blit, open a folder: each file's row ends in its size, a folder's in an arrow,
  and beside the folder's name it says how many folders and files there are. (0068)
- [ ] In the server's settings for your user, prefer an audio language other than a file's
  default and set subtitles to "Always" in some language; play a file that has both inside
  (season 2 of "Spike Show" on the test server): it starts with those. Set subtitles to
  "None": a file that marks subtitles as its default starts without them.
- [ ] Pick another audio track and other subtitles on an episode and let the next one
  start: it has the same languages. Is the change of audio at its start heard?
- [ ] Pick another audio track and other subtitles while something plays, leave, and play
  it again: it starts with what was picked. Another client of the server shows the same.
- [ ] In Blitfin, play something with subtitle files beside it ("Spike Long" on the test
  server): the one the server picks is on from the start, the list names them all, and
  picking another changes the line at once.
- [ ] Play an episode to its end: the next one starts. Is there a gap or a flash between them?
- [ ] Ten seconds before an episode ends a card says what follows and counts down. Click "Play
  now" on one, "Stop after this" on another (it ends there, back at the grid), and press
  escape before the card shows (back at once). Does the card sit well above the bar, in a
  small window and in fullscreen?
- [ ] Close the window while something plays, and quit from the system's menu: Jellyfin's web
  client shows where playback stopped.
- [ ] A 4K HDR file: does it look right on an HDR display, and on an SDR one?
- [ ] Play something longer than the display's sleep time without touching anything: on macOS
  the display stays on; paused, it sleeps as usual. The same on Linux, **on GNOME and on
  KDE, under Wayland and under X11, where it was never tried**: the compositor is asked
  there and the desktop over its message bus, and only sway and a stand-in for a desktop
  were seen to be. Under X11 with a bare window manager too, where neither is there to
  ask. (0030)

## Game controllers (0035)

Nothing here was ever tried with a real controller: only with presses made up by a script,
and with controllers made up in a Linux kernel (docs/linux-runs.md).

- [ ] `cargo run -p app --example pads`, then every button, the D-pad and both sticks of
  each controller at hand. It says when one comes and goes, of which kind it is, and prints
  each press by its name here (`accept`, `back`, `west`, `north`, `lb`, `rt`...) and by what
  is printed on that controller. Is each button the one meant?
- [ ] Plug in an Xbox controller, by cable. In Blitfin: the D-pad and the left stick move
  the selection, and holding one goes on moving. A opens and plays, B goes back.
- [ ] The same with a PlayStation controller (✕ accepts, ○ goes back) and a Nintendo one (A,
  the right one of the two, accepts; B goes back). If the two are the wrong way round, does
  `BLIT_PAD_ACCEPT=east` or `=south` put them right?
- [ ] The same over Bluetooth. Switch a controller on while the program runs, and off again.
- [ ] A controller with a switch for how it reports (8BitDo and the like): each position.
- [ ] A cheap one whose D-pad reports as an axis: does it move the selection once per push?
- [ ] In the grid: X marks watched, Y shows the page, the bumpers go by pages, the triggers
  to the ends, the left stick pressed marks a favourite, the right one opens the letters,
  the small left button searches, the small right one opens the list of what else there is.
- [ ] In the player: A pauses, left and right step, up and down change the volume, the
  bumpers go along the queue, the left stick pressed switches the sound off, the right one
  goes full screen, B leaves.
- [ ] In the player, on something with subtitles: X opens their list, on the row of what is
  on. Up and down move, A picks, B or X closes. Y the same for audio tracks where there are
  two, the small left button for the qualities; another list's button changes lists. On the
  keyboard: shift with S, A and Q, then up, down, enter, escape.
- [ ] Sign out, then sign in with the controller alone: up and down go through the fields, A
  brings a board of keys, the bumpers switch to capitals and to signs, the triggers go to the
  field before and after, the small right button puts the board away and then signs in.
- [ ] The small left button in the grid searches with the board of keys; typing on it finds
  things as typing on a keyboard does. Put away, the keys are on what was found; up from
  the first row, left and right move the caret, and the board types where it stands.
- [ ] A line at the bottom of the grid, under the title in the player and under the form
  says what the buttons do, in the words printed on the controller in the hand (A and B, ✕
  and ○, Nintendo's). It is not there before a controller is used.
- [ ] With another window in front, the controller does nothing here.
- [ ] Rest a thumb on a stick without pushing it: nothing moves.

## Being controlled (0022, 0043, 0044, 0047)

- [ ] In Jellyfin's web or mobile client, "Play on" lists Blitfin. Play something on it, pause,
  seek, change the volume, stop.
- [ ] From there, on something with two languages: pick the other audio, other subtitles,
  no subtitles. Blitfin follows each. The same after turning Blitfin's quality down until
  it says "converted by the server". (0043)
- [ ] From there: play a series, a playlist, a season on Blitfin: all of it plays, in order,
  and "next" and "previous" go through it. While something plays, "play next" and "add to
  queue" on something else: it comes right after, or last. (0044)
- [ ] From there, the remote's arrows, select and back move around Blitfin's grid as its
  own keys do, and its rewind and fast-forward step through what plays. Text sent from
  there goes into an open search. With "Switch user" showing, none of it does anything.
  (0047)
- [ ] From the server's dashboard, send a message to Blitfin's session: it shows over the
  grid and over a movie, and goes by itself. (0047)

## Watching together (0071)

With two machines, or the program and a browser, signed in as two users of one server.

- [ ] "Watch together" in the list of more: "Start a group" on one. On the other the group
  is listed with who is in it; joining says so on both, and both show the sign with "2"
  beside the face.
- [ ] One picks a film: it plays on both, from where that one had left it. By ear, with
  both in one room, the two are in step: no echo.
- [ ] Either pauses, plays on, steps and drags the seek bar: the other does the same, and
  after a moment they are in step again. A speed (`]`) is turned down with a line that
  says why.
- [ ] One goes back from the player: the other plays on and is not held up by a seek. The
  list about the group has "Watch what the group plays", which goes to where the group
  is by now.
- [ ] One leaves the group and joins again while it plays: the other pauses for a moment,
  then both play, in step.
- [ ] In the player the sign with the count stands at the top right while the controls
  show. A click on it, or `shift-g`, lists "Stay in the group" and "Leave the group";
  leaving plays on alone, and the other's pause no longer reaches it. With a controller
  the way there is "Watching together" in the options.
- [ ] A series: at an episode's end both go on to the next together.
- [ ] While the group plays, one goes back to the grid and picks "Play next" in the list
  of more for a film: the other's picture does not stop for it, and at the end of what
  plays (or with "next" in the player) both go on to that film. "Play last" puts one after
  everything.
- [ ] "Shuffle" and "Repeat" in the list about the group, in the grid and in the player
  (`shift-g`): the other's list says the same a moment later. With "Repeat" at "One" the
  same thing starts again for both at its end; at "All" the first comes after the last.
- [ ] One on a slow connection (or with the quality turned down until the server
  converts): when it has to wait, the other waits with it, and both go on together.
- [ ] Audio, subtitles and the volume are each member's own: changing them on one changes
  nothing on the other.
- [ ] All of it with a controller: the lists, joining, leaving, and the player's buttons.
- [ ] The server's own web client as the other member: it and Blitfin follow each other.
- [ ] "Switch user", signing out, and quitting while in a group: the others are told that
  the member left.

## The system's media controls (0048)

Nothing here was tried by a script: a media key pressed by one is heard by the whole machine.

- [ ] While a film plays, the keyboard's play key pauses it and plays it on. With several
  things queued (a series), its next and previous keys go through them.
- [ ] The system's own panel (Control Centre on macOS, the media widget of GNOME or KDE)
  shows the film's title and how far it is; pause there, and drag its bar: Blitfin
  follows. The same for Blit with a file.
- [ ] A headset's button pauses and plays on.
- [ ] Music plays in another program; start a film: the keys now go to the film. Leave the
  player: the film is gone from the panel, and the keys go to the music again.
- [ ] Linux: `playerctl -l` lists `blitfin.instance<number>`; `playerctl play-pause`,
  `next`, `position 30` do that; two of Blit at once are two entries.

## Answers kept, and asked for ahead (0072)

Scripted runs were of the page in a browser without a window, and of the connection
against the disposable server. Nothing of it was seen in the programs' own windows.

- [ ] Start Blitfin a second time: home's rows, a library and a film's page each show at
  once what they showed before, and nothing jumps when the server's answer comes.
- [ ] Rest the pointer on a card for a moment, then click: the page is there whole. The
  same with the selection moved by keys, and by a controller.
- [ ] With the grid open, watch part of something on another device: "Continue watching"
  has it a few seconds later. Add a film to the server: it shows without leaving the
  library.
- [ ] In a library of more than a hundred, go to a card far down, open it, come back: the
  selection is on that card.
- [ ] Sign out, and look into the cache directory: `answers/` holds nothing of that user.
- [ ] A server far away, or a slow one: a page opened for the first time shows its card,
  then the rest; nothing asked ahead gets in the way of what is picked.

## In a browser (0055)

Build the page and hand it out as `docs/web.md` says. Scripted runs were in the browsers
Playwright brings, without windows and without sound.

- [ ] **Chrome, Firefox and Safari themselves**, each: sign in by typing, home shows with its
  pictures, a film plays with sound, in step with the picture.
- [ ] Reload the page: home shows without the form. Sign out: the form is back, and after a
  reload too.
- [ ] Text in the form: paste an address, a name with an accent, a password manager's
  filling in (the fields are drawn, not the browser's own: it may offer nothing). Copy
  out of a field and paste elsewhere. In Firefox too, which no scripted run typed in (0064).
- [ ] Click the picture: pause. Double click, `f` and the button: full screen with the
  picture and the controls both, and escape leaves it.
- [ ] Subtitles: on, they stand over the control bar while it shows and at the bottom when
  it does not. In Safari they look as the system's setting for captions says.
- [ ] An episode with audio in two languages (a Matroska file: converted): the other audio
  from the list, then subtitles that are pictures, each after a moment's wait, from where
  it was.
- [ ] **An MP4 with two audio tracks**, which a browser plays as it is (none is among the
  fixtures): the list offers both, the second is a conversion, the first is the file again.
- [ ] Open the page with `?item=<part of a name>` in a new tab: if it stands still until a
  key or a click, the bar says paused, and one press plays.
- [ ] A game controller: after one press with the page in front, it moves at home, plays,
  pauses, opens the lists. With a PlayStation one, the rows of hints show its four signs
  (cross, circle, square, triangle) and not boxes.
- [ ] A library with names in Chinese, Japanese or Korean: they draw, if heavier than the
  rest. Ones in Hebrew, Arabic or Thai are known to be boxes.
- [ ] From another Jellyfin client, with the page playing: pause, seek, stop, and "play on"
  the page from that client's list of devices.
- [ ] A media key, and the system's panel of what plays: the title is there, pause and play
  work, the next and the one before where there is one.
- [ ] The display stays on while something plays, and goes off as usual when paused. Then
  switch to another tab and back, and see whether it still stays on (it is asked for again;
  seen only with the taking away played by a script).
- [ ] The page over `https` with the server over `https`, from a proxy; and the page from
  another address than the server's.
- [ ] A phone or a tablet: nothing was tried, and nothing is made for touch.
- [ ] Firefox with a window: is it drawn with WebGPU or WebGL, and does text look right?
- [ ] Narrow the window: the grid reflows; the control bar leaves buttons out as on the
  desktop.

## Per platform

- [ ] **macOS**: all of the above. Full screen through the green button too, also from
  the small window (0050).
- [ ] **Linux, Wayland, GNOME and KDE**: the picture is under the controls and moves with the
  window; nothing of the desktop shows through while browsing; a fractional display scale
  (0006, 0017).
- [ ] **Linux, X11**: the picture covers the controls, which is known; keys still work.
- [ ] **Linux, either**: `t` does nothing and the list of options has no row for a small
  window (0050).
- [ ] **Windows**: nothing was built or run there yet (0005).

## Known rough edges, to judge rather than to check

- The system's panel shows the title alone: no picture, no name of the series. At Blitfin's
  grid nothing is listed there, so a media key does nothing until something plays (0048).

- Subtitles jump up when the control bar shows and back down when it goes (0024).
- The small window stays where the big one was, not in a corner, and is not above another
  program's full screen (0050).
- While sound is passed through, the volume keys and mute move the window's volume and
  change nothing: it is the receiver's then (0045).
- Nothing says that an intro was skipped unasked: the picture jumps. And one choice covers
  every kind, the credits of a movie included (0046).
- A field has no undoing and no menu under the right button, and tab does not reach the
  form's buttons (0064).
- A level's cards take their shape from its first item (0023).
- Picking a movie plays it at once; its page is a key away (`i`). Other clients show the page
  first. Asked, and it stays so. (0031, 0058)
- Home has the libraries last (asked, and it stays so: 0058). Tracks are named as the
  server names them, the format included. A touch screen in a browser has no way to
  type. (0057, "Left as it was")
- Are six steps the right ones, and the last big enough, on a television that the system
  does not scale? The subtitles' steps are less steep than the screen's: right so? (0058)

## The macOS applications (0052)

Made with `python3 tools/package/macos.py`. None of this was ever done by a person.

- [ ] Open Blitfin's disk image, drag it to Applications, start it by a double click: the
  form, or the server of last time. The settings and the sign-in are those of `cargo run`.
- [ ] The same with Blit: the list of your folder for films. Then, in the Finder, "Open
  With" on a film offers Blit, for an `.mkv` too, and what a double click on a film opens
  is what it was before. Open one while Blit is not running, and one while it plays another.
- [ ] The first time the form looks for servers nearby, the system asks whether Blitfin may
  use the local network, in the words of the application.
- [ ] The keychain asks once whether Blitfin may read what it kept, and again after every
  new build while the signature is ad hoc.
- [ ] On a Mac without Homebrew: it starts, plays, and shows subtitles that are text (seen
  on this one with Homebrew's directory made unreadable; never on another).
- [ ] From a copy that was downloaded: the system refuses it until it is allowed under
  Privacy & Security, since nothing is notarized.
- [ ] A game controller works in it as in `cargo run`.

## The Flatpaks (0056)

Made with `tools/package/flatpak.sh blit` and `blitfin`. They ran in a container, under a
compositor without a screen; nobody ever installed one on a desktop.

- [ ] `flatpak install --user` the file on GNOME and on KDE, where the runtime is not yet:
  it is fetched from Flathub. The program is then among the desktop's programs under its
  name and with its icon (0059; in the package, never seen on a desktop), and its window
  goes with that entry in the dock or the task bar and is not a second, nameless one.
- [ ] Blitfin: sign in, quit, log out of the desktop and in again, start it: the server of
  last time without a password. The desktop's keyring holds one item for it.
- [ ] Sound is heard, and follows the desktop's volume and its choice of output. With
  surround sound handed on undecoded (0045) to a receiver, if there is one.
- [ ] A game controller that was plugged in before the program started works, and one
  plugged in while it runs. As a user in the group `input`, on a machine with a touchpad
  or a drawing tablet: does that move the selection (0035: without udev, as in a Flatpak,
  `gilrs` takes one for a controller where it may read it)?
- [ ] While a film plays the display stays on and the desktop's media controls show it,
  with the keyboard's media keys working; paused, the display goes dark as usual.
- [ ] Blit: in the file manager, "Open With" on a film offers Blit, and it plays it, with
  the subtitle file that lies beside it. A film in `/tmp`, which Blit cannot read, opened
  that way: does it play (Flatpak hands such a file over by another path) or say why not?
- [ ] On a machine with an NVIDIA card: it draws, and the card decodes (Flatpak brings its
  own copy of the driver's libraries, which has to match the host's).
- [ ] The pointer looks as it does in the desktop's other windows.
- [ ] The form offers the servers that answer on the local network (0039).

## The benchmark (0054)

- [ ] Install Jellyfin Desktop, sign in to the same server, and with it in front run
  `python3 tools/bench/bench.py --other "Jellyfin" --server <address> --user <name>` once
  while browsing in it and once while it plays the 1080p movie. The plan's target: Blitfin
  holds at most half its memory while browsing, and drops no more frames (its own it has
  to say itself; where it does was not looked up). Never done: it is not on the machine.
- [ ] Scroll a library with the wheel or two fingers on a display at 120 frames a second:
  does it stutter? A window drawn anew for every frame misses one in six there, and what
  that looks like to a person nobody has said.
- [ ] While a film plays, look at what the system's own monitor says the program takes of
  the processor: the tool said a sixth of one for 1080p that the hardware decodes.

## What every screen offers (0057)

Seen in pictures of the page, and on macOS of Blit's list, of home, of the question before
signing out and of one button's name. Not on Linux.

- [ ] Playing, outside a browser: rest the pointer on each button of the bar and on the
  arrow back. Its name and its key show above the bar after half a second, and go when the
  pointer does. Seen for "Full screen" alone, in a scripted run.
- [ ] On a touch screen: a long press on a button of the bar shows its name. Never tried.
- [ ] A page about a movie half watched: "Resume from …", "Play from the start", "Mark
  watched", "Add to favourites", each by click. The marks change on the page at once.
- [ ] A library: each of the bordered choices by click opens its list; a click beside the
  list closes it and opens no card. Narrow the window under 640 points: they go, and
  the list under the face at the top right has them.
- [ ] Use a controller, then press a key: the line along the bottom is of keys again.
  Press a button: of buttons.
- [ ] Stop the server while home shows, then open a library: what is wrong in a line of its
  own and "Try again" (seen, through a stand-in that stopped); start the server and click
  it, or press enter: the library shows. That half never seen.
- [ ] `w` on a series, a season, a collection: it asks, "Leave as it is" lit; "Mark
  watched" marks every episode. On a library's card: nothing. The asking seen, the marking
  of a whole series never (it would change the test server's marks).
- [ ] The mark in the corner of a card, by click: its page, and nothing plays. On a touch
  screen only the card the keys are on has it: is that enough?
- [ ] While something plays, press a key: what the keys do shows under the title, and goes
  when the pointer moves. Enter pauses and plays.
- [ ] While a code waits to be let in: "Give up" by click. Never tried by click.
- [ ] With a controller, in search and in the form: click the keys of the on-screen
  keyboard with a mouse (seen in the page), and with a finger (never).
- [ ] Start with `--item` and a name nothing has: the words, and "Go to home" by click, by
  enter and by a controller's buttons.
- [ ] Hold the pointer's button down on a button, on a row of a list, on a card (0065): each
  is a step brighter than under the pointer alone, a card's edge the accent. Seen in a
  browser for the list of more and a card, by a script. Are the steps enough to see, and not too much?
- [ ] In a library of many (0065): the bar at the right edge. Take it and drag, also with
  the pointer off it meanwhile; press beside it; let go over another window and come back.
  The same at home, on a page with many sections, in "Genre" of a big library, in the
  player's list of subtitles in a small window, in Blit's list of a full folder. Done by
  a script in a browser, for the library; never by hand.
- [ ] A mouse with a button for going back (0065): out of a library, out of a search, out
  of the player (a list first, then full screen, then back), up a folder in Blit. In a
  browser: does the page stay?
- [ ] Make the window as small as it goes: 320 by 180 points, and something still to find
  in it. The player's small window (`t`) still comes out 400 wide.
- [ ] After the critique (0066): widen and narrow the window on home, in a library, on a
  page. The cards' row ends as far from the right edge as it begins from the left, and
  pictures stay sharp. In a very wide window too, and at each size.
- [ ] Type an address without its beginning (0066): `192.168.1.10:8096` is asked at as
  `http://`, a name with dots as `https://`, and the field shows which. Never run against
  a server on the internet.
- [ ] A file with audio or subtitles in a language the list does not know: its letters
  stay. One with a title and a language: "Commentary (English)".
- [ ] Pause, with the keys: the line says "space play". Narrow the window: the line goes
  on to a second line, nothing of it is cut.
- [ ] Open a big library on a slow server: the sign turns where the cards will be, with
  "asking the server" (seen, with the server held still). An empty library: "nothing here"
  in the middle (the words seen for a search alone).
- [ ] Start Blit with nothing (0067): its mark, "Play a video", a line, "Open…". Click it,
  and press `cmd-o` (`ctrl-o`): the system's dialog. Pick a file: it plays. Give up in the
  dialog: nothing happens, and it can be asked for again. On Linux without a portal for
  it: the list of files comes. Make the window low: the mark goes, the rest stays whole.
- [ ] Hold a file over Blit's window (0067): a dashed line around all of it, "Drop to
  play". Take it away again: as before. Drop it: it plays. Drop one while another plays.
  Drop a folder: its list. (Seen by a scripted run's `hold:` and `drop:`, which is GPUI's
  part of it; the system's part, a file really dragged from the Finder, is not.)
- [ ] On a Mac, with the pointer on the picture (0067): a click pauses and another plays
  on, a double click goes to full screen and back, the wheel turns the volume, moving the
  pointer brings the controls back and they go again. (A click seen by a scripted run's
  `click:`; the rest by hand only.) Then the keys: `space` still pauses after a click.
- [ ] Close either program by the window's own button with `BLIT_LOG=warn` in a terminal:
  nothing is said (0067; it said "window not found" on a Mac). On Linux and Windows too,
  where nothing was changed.
- [ ] Let a file play to its end in Blit (0067): the last picture stays, with the bar and
  "play again". `space` plays it from the start. `escape` goes back to where it was picked:
  the line and the button, or the list.
- [ ] On a Mac, the menu bar (0067): "Quit", "Open…" in Blit, "Close", "Keyboard
  Shortcuts", each with its key beside it, each doing it. `cmd-q` and `cmd-w`; on Linux
  `ctrl-q` and `ctrl-w`.
- [ ] No line of keys anywhere until `?` (0067): then it is there, ends with how to hide
  it, and stays through other screens until `?` again. With a controller: its line, short,
  and no key's name anywhere. Back at the keys: gone.
- [ ] In a library, "Filter" and "Sort" (0067): pick a genre, a year, "unwatched"; the word
  at the top says which, lit. Its first row takes all of it away.

## The icons (0059)

Seen as pictures at 16 to 128 pixels, and inside the macOS applications as files. Never
where an icon shows.

- [ ] `python3 tools/package/macos.py`, then the two applications in the Finder (as
  icons and as a list), in the Dock while they run, and in the window that switches
  between programs: Blit's is a triangle of blocks, Blitfin's a fin of them. If the
  Finder shows the plain one of before, it remembers: move the application and back.
- [ ] Are the two told apart at a glance in the Dock, side by side? Does Blitfin's say
  anything at 16 pixels, in a list, or is it a chart of bars there?
- [ ] On a light Dock or desktop: the dark tile holds, and its edge is not lost.
- [ ] A Flatpak of each, installed: the icon in the desktop's list of programs and by
  the window, on GNOME and on KDE. Built with it on 2026-12-21 and the files looked
  at; there was no desktop to show it.
- [ ] The page in a browser: the icon in the tab, among the bookmarks, and on a
  tablet's home screen after "Add to Home Screen".
- [ ] The app on an Android phone and on an iPhone: the icon on the home screen and in
  the list of apps fills its shape, dark, with no white about it. On Android with
  "Themed icons" on: the blocks alone, in the system's colours. On a television: the
  banner. Seen in the emulator and the simulator only.

## How big everything is (0058)

Seen in pictures of the page in three browsers, and on macOS of home at one step and of a
line of subtitles at two. Not on Linux, and on no television.

- [ ] On a television, from where one sits: the list of more (start), "Settings", "Size of everything",
  each of the six steps with a
  controller (left, right, and the button that accepts for the next). Everything grows,
  nothing is cut off, the cards still fill the width. Which step reads well from there?
- [ ] At a big step make the window small: nothing grows past what fits, down to a window
  of 640 by 360 points, and grows back as the window does. Full screen too.
- [ ] Sign out at a big step: the form is as big as it fits whole. `cmd -` and `cmd +`
  (`ctrl` elsewhere), the two upper buttons of a controller, a click on a bar. With a
  controller the on-screen keys show whole under the form at every step.
- [ ] Quit and start: the step is kept. In a browser: load the page again.
- [ ] Play something with subtitles, change the screen's size: the subtitles follow. Then
  the list of subtitles, "Size", another step: they change alone, at once, while it
  plays. Change the screen's size again: they stay. "Same size as everything else": they
  follow again. In both programs; Blit forgets it when it quits.
- [ ] The same in a browser, with the bar of controls showing: the line stays clear of the
  bar at every step, from the first moment it shows (seen in Chromium, Firefox, WebKit
  without a window).
- [ ] Subtitles with a look of their own (ASS), outside a browser, at a big step: are they
  where they belong, or pushed out of place? Never tried: the test media has none.
- [ ] Subtitles that are pictures (the French and German ones of the test season's last
  episode): they stay as big as they are, whatever the step. Is that missed?
- [ ] A film narrower than the window in a browser (a tall window): the subtitles are
  sized by the window's height, not the picture's. Too big?

## Blit's list of files (0053)

- [ ] `cargo run -p blit` with nothing: the list of your folder for films. Arrows, enter,
  backspace; a click on a row opens it, one on the arrow before the folder's name goes up
  a folder (0057; the arrow seen, never clicked); escape from what plays leads back to the list, on
  that file (seen in pictures and scripted runs; the click never tried).
- [ ] Drop a file on the window, on the list and while something plays: it plays. Drop a
  folder: it is listed. Never tried.
- [ ] A folder with thousands of entries, a folder on a slow or absent disk, a folder that
  may not be read: the list stays usable and says what is wrong.
- [ ] With a controller, all of it.
- [ ] With the packaged Blit (above): "Open With" in the Finder, for a file while Blit is
  not running and while it plays another (both tried with `open -a`; never from the
  Finder).

## Windows (0060)

Built and run in a virtual machine without a graphics card (`docs/windows-runs.md`), and on
no Windows machine. All of this is for the first one:

- [ ] Both programs start, by a double click and from a terminal, and a file plays with
  sound. Never heard: every run was silent.
- [ ] What a graphics card decodes (`BLIT_LOG=info` names the decoder mpv picked), a film in
  4K, a film in HDR on a display that shows it, and how evenly the frames come
  (`--check 20 --frames`).
- [ ] Full screen and back, on the display the window is on and on a second one; the window
  dragged between displays that scale differently.
- [ ] With GPUI's word changed: the controls over the picture while the window is dragged
  and resized, and nothing flickering between them and the picture. With GPUI as it comes:
  the picture covers them, and keys and clicks still do what they do.
- [ ] The media keys of a keyboard and the panel Windows shows for what plays: the title,
  pause, the place. Written, never tried.
- [ ] The display stays on while something plays and goes off again after
  (`powercfg /requests` in a terminal with an administrator's rights names the program).
- [ ] Blitfin signs in, and after a restart goes back in without asking: the token is in
  Credential Manager, under the program's identifier.
- [ ] A game controller, of each kind at hand: every screen, as elsewhere.
- [ ] `t` in the player: the small window stays above the others, and goes back.
- [ ] Blit's list of files on a machine with more than one drive, a stick plugged in among
  them: up from the top of a drive lists them, and each opens (seen in a virtual machine
  with one disk and two drives with no disc).
- [ ] The zips (`tools\package\windows.ps1`), unpacked on a machine that never had Visual
  Studio or its runtime installed: both programs start. What Windows asks the first time,
  the programs being unsigned; how long the first start takes; the icon in a folder's
  list, on the taskbar, pinned there.
- [ ] A release build started by a double click opens no console window; started from a
  terminal with `--check 5`, it says there what happened (seen in a virtual machine).

## Settings in one place (0073)

Seen in pictures of the page in a browser without a window, by keys, by a click and by a
pretend controller, and an episode played to its end there with "Play the next episode"
off; "Clear what is kept" in a test against the test server. In no window of the programs
themselves, on no television, with no real controller.

- [ ] The face at the top right, "Settings": the screen shows, "Playback" with the three
  blocks under it, its first row lit, and beside the rows what that row does. `cmd-,` (`ctrl-,` off macOS) from home, from a
  library and from a page opens it too, and on a Mac "Settings…" under "Blitfin" in the
  menu bar, which is grey on the form to sign in and in the player.
- [ ] The sections: a click on "Subtitles" shows its eight rows and nothing else, on
  "General" its two and the line that says the version and who is signed in. `tab` and
  `shift-tab` go from one to the next and round, from any row. Up from a section's first
  row: the white line is around the section's name and no row is lit; left and right
  there show the section beside, and no further than the first and the last; down, or
  `enter`, is on the first row again.
- [ ] Up and down: every row of the section in turn. Left and right on a row of several: one back, one on, and
  no further than either end for the quality, the jump, and the subtitles' opacity and
  position; round for their other looks.
  `enter` and a click: the list of all of them (0077, below).
- [ ] A switch: `enter`, `space`, a click flip it; right is on, left is off.
- [ ] The subtitles' eight rows: the line beside them, there for all of them, stands on a
  picture from the library and changes with each, its size, its colour, how much of the
  letters there is, how heavy they are, what is around them and in which colour, what is
  behind them ("Dim"
  lets the picture through, "Black" does not), how high it stands. Play something with
  subtitles: they are as the line was. (0076)
- [ ] "Size of everything" up to the last step: the screen grows and the lit row stays in
  view. Narrow the window under 960 points: what a row does is said under its name
  instead, on the lit row only.
- [ ] "Video quality" at "480p", then play a film bigger than that: the player's list of
  options has the tick at "480p" and says "converted by the server", and the picture is
  that size. Set it back to "Original". On a 4K television: "4K" and "1080p" with a 4K
  file, which was tried against the test server only. (0075)
- [ ] "Play the next episode" off, then an episode to its end: it stays on its last
  picture with "Next" and the name of what follows, "Play now" and "Not now", and nothing
  counts down. "Play now" (or `enter` on it, or the upper right button of a controller):
  the next one plays. On again: the next one starts by itself after its countdown.
- [ ] "Jump back and forward" at 30 seconds: left and right in the player go half a
  minute, and a controller's ways to move. Quit and start: kept.
- [ ] Outside a browser: "Pass surround sound through" is there, and is the switch of the
  player's audio list, the last row of "Playback". In a browser it is not there.
- [ ] "Clear what is kept": "Cleared", with a tick. Home after it shows nothing until the
  server answered, once, and pictures come anew; nobody is signed out and no setting is
  lost. The folders `answers/` and `pictures/` under the cache are empty right after.
- [ ] With a controller: start, down to "Settings", accept; the ways to move, accept for
  the next, back to leave. The line at the bottom says so in the controller's own names.
  The two upper buttons go from section to section, and their caps stand after the names.
- [ ] `?` shows what the keys do here, and the lit row stays in view above the line.
- [ ] While in Settings, another client sends something to play, or a group one is in
  starts something: the player comes, and going back from it lands at the grid.

## A row of several lists them all, and Blit's Settings (0077)

Seen in GPUI's test window (the keys, a click, a controller's presses; Blit's sign, key
and start button) and, Blitfin's, in pictures of the page in a browser without a window.
Blit's Settings in no window of its own, on no system; no real controller.

- [ ] Settings, "Video quality", a click on the row: all five under its end, a tick at
  what is set. The pointer over another lights that one and no row behind the list; a
  click picks it and the list goes. Open it again and click beside it: it goes, nothing
  is set, and the row that was under the click is not pressed.
- [ ] The same by the keys: `enter` lists, `up` and `down` go through and stop at the
  ends, `enter` picks, `escape` puts it away and a second `escape` leaves Settings.
  `left` and `right` on the row still set it without the list.
- [ ] The small arrow down at the end of every row of several stands in one column, and
  stays there while the row goes from "480p" to "Original".
- [ ] The last row of a section that fills the window, its list opened: all of the list
  is inside the window.
- [ ] With a controller: no list. Accept is the next and round; on the lit row a sign
  back and a sign on, which do not move as the name between them changes. Press a key:
  the arrow down is back.
- [ ] "Edge colour": the line beside the rows has its outline, or its shadow, in the
  colour picked. Play something with subtitles, in mpv and in a browser: the same there.
  With "Edge" at "Shadow" and a background behind the words, the background is what
  shows.
- [ ] Blit, started with nothing: the sign at the top right, `cmd-,` (`ctrl-,` off
  macOS), and on a Mac "Settings…" under "Blit" in the menu bar each show Settings, with
  "Subtitles" and "General". Back is the start again, and `enter` there asks for a file.
- [ ] Blit's list of files: the sign at the end of its bar, and a controller's start
  button (said in the line at the bottom). Back is the list, on the row it was on.
- [ ] Blit, "Size of everything" at a higher step in a big window: all of Blit is drawn
  bigger, the player's controls too. Quit and start: kept. The subtitles' look set here
  is how a file's subtitles are drawn.
- [ ] Blit while something plays: `cmd-,` does nothing, and the menu's entry is grey.

## The player's lists (0078)

Seen in tests of the player's lists, on the design page, and in pictures of Blitfin as a
page in a browser without a window (an episode with two languages of sound and four of
subtitles). In no window of the programs themselves, where mpv says more of a track than
a browser does.

- [ ] Play something and open each list (`shift-s`, `shift-a`, `shift-q`, their buttons,
  west, north and select on a controller): a panel over the right end of the controls,
  as high as its rows. The heading, the seek bar and the buttons stay where they were.
- [ ] A file with a dozen subtitle tracks: the rows scroll under "Subtitles", which has
  "Off" and the tracks and nothing else, and nothing is cut by the window's edge.
- [ ] The rows of a track list: the language as the name ("English"), and small under it
  what tells it from another: a title, "Forced", "SDH", "5.1", "Dolby Digital", "SRT",
  "External". No language said twice, no "SUBRIP" in capitals, no number for a name or
  under one, no "Stream.srt". Two that read the same: "English", "English 2". One that
  says no language: "Unknown language".
- [ ] Blitfin, a file of subtitles beside the video on the server: "Arabic" with
  "SRT · External" under it. Subtitles the server draws: "In the picture" last.
- [ ] Options, "Subtitle appearance": the size and the seven rows of the look, each
  working as before. `escape`, a controller's back and the sign before the name go back
  to the options, on that row; once more closes.
- [ ] Options: "Quality" says the one in use, and leads to them all with how it is
  delivered over them (Blitfin); "Speed" says how fast, `left` and `right` on it step,
  `enter` leads to the seven with a tick. Back from either is the options, on that row.
- [ ] Options, "Pass sound through to a receiver", with a receiver that takes it: the
  switch flips and the list stays. The audio's list has no such row, and a file with
  one audio track has no button for audio at all.
- [ ] A switch that is off, on the row the selection is on, in the options and in
  Settings: its grey shows against the row.
- [ ] "Picture in picture" in the options, and `t`: the window small above the others,
  and back (macOS, Windows). On Linux no such row.
- [ ] In that small window, open a list: it stays within the window, over the controls.
- [ ] The pointer resting on the button of an open list: no tip over the list.
- [ ] Blit's Settings, "Subtitles": the line stands on a picture, a road under a bright
  sky. Blitfin's: that one for a moment at most, then one of the user's own.

## The page as a container image (0079)

Made and tried with podman on one machine, from a page built for trying. Sent first
with 0.2.0: the job held, and the image is given to anybody who asks, for both
processors. Nobody has pulled and run what was sent.

- [x] After the first release with an image: the job `image` of the release's run is
  green, and `blitfin` is there with the version and `latest` (0.2.0, 2026-12-26).
- [x] The package is public: asked for with no sign-in, it is given (the same day).
- [ ] From another machine: `podman run -d -p 8080:80 ghcr.io/jcquintas/blitfin`, then
  `http://localhost:8080/` shows the form to sign in, and signing in to a server on
  `http://` works and plays.
- [ ] The same on a machine with an ARM processor (a Raspberry Pi, a Mac).
- [ ] After a later release: pull, start anew, open the page: it is the new one, with
  nothing cleared in the browser.

## The page in an Android app (0080)

The package builds and ran on the SDK's pretend phone and a pretend device the size of
a television (docs/decisions/0080 says what was seen there). No real device has had it,
and the pretend ones ran without sound.

- [ ] `adb install -r target/package/Blitfin-<version>.apk` puts it on a phone (or the
  file, opened there).
- [ ] On a phone: the app starts on the form, the keyboard comes up for a field and does
  not hide it, signing in to a server on `http://` works, home shows, a film plays, with
  sound.
- [ ] The display stays on while it plays, and goes off as usual on a page left alone.
- [ ] "Back" goes back a level, closes a list, leaves the player, and from home leaves
  the app. The app comes back where it was.
- [ ] Turned tall and wide again: the page follows, and what plays plays on.
- [ ] Watching together and another client's remote control work (they need the server's
  socket, over `ws://` from a safe page).
- [ ] On a television: the app is among the launcher's, with its banner. A remote's
  arrows move, its middle key opens and pauses, "back" goes back and from home leaves.
- [ ] On a television: the form to sign in can be filled in with the remote (0081, below).
- [ ] A game controller on either: the page takes it as a controller (its line of
  buttons shows), and nothing moves twice for one press.

## The page in an iOS app (0083)

The app ran in Xcode's simulator with no window, steered through the page. No finger has
touched it and it has been on no device: one for a device is built, and takes signing
with an account of Apple's to run on one (`docs/building.md`, "iOS").

- [ ] In the Simulator's own window: the app starts on the form, inside the screen's
  corners and its notch. A field touched brings the keyboard, the field stays in view
  over it, and the keyboard's key for going on goes from field to field and signs in.
- [ ] Home, a page, the search, by touch. A row of cards goes along under a finger, and
  has no arrows over it (0086).
- [ ] A film plays in the page, with sound; a touch pauses and brings the controls.
  The device's own keys set how loud it is, and the player has no line for that.
- [ ] A finger drawn in from the left edge goes back a level, closes a list, and leaves
  the player. From home it does nothing.
- [ ] Turned on its side and back: the page follows, and what plays plays on.
- [ ] The display stays on while something plays, and goes off as usual otherwise.
- [ ] Closed and opened again: still signed in.
- [ ] Left behind other apps that take much memory (a game, the camera) for a while,
  and come back to: the page, from home if iOS had ended it, and not an empty screen.
- [ ] On an iPad: the same, any way up.
- [ ] On a real iPhone, signed with a team (`docs/building.md` has the two ways): it
  installs and starts, the system asks whether the app may reach the network at home,
  and a server there on `http://` then answers.

## The Android package in a release (0082)

- [x] The first release with the key among the secrets: the job `android` made
  `Blitfin-<version>.apk` (and not a package for trying), and the release has it
  (0.3.0, 2026-12-27). `continue-on-error` is out of that job.
- [ ] That file installs on a real phone or television, and the next release's installs
  over it without taking anything off first.

## The iOS app in a release (0084)

- [x] The first release with the job `ios`: the run made `Blitfin-<version>.ipa` and the
  release has it (0.3.0, 2026-12-27). `continue-on-error` is out of that job.
- [ ] That file, put on an iPhone with AltStore, SideStore or Sideloadly and an Apple
  account that costs nothing: it installs, starts, and signs in to a server at home.

## A remote control reaches everything (0081)

Seen in a browser without a window and on the SDK's pretend television, with keys sent
to it as a remote's. No real remote has been held.

- [ ] On a television, the form: the middle key on a field brings the television's own
  keyboard, which the remote works; what is typed arrives; the field typed into stands
  alone over it; the keyboard's key for going on goes to the next field, and signs in
  from the last; "back" puts it away.
- [ ] On a phone: no field is under the keyboard, upright or held wide, on the form
  and in the search. On a phone with Android before 15 too.
- [ ] Down from the password: "Sign in" and "Use a code from another device" get the
  white line in turn, and the middle key presses the one it is on.
- [ ] Home: `up` from the first row puts the line on "Home" in the bar. Along it to a
  library, the search and the face; the middle key opens each; `down` and "back" return
  to the card.
- [ ] From the face: Settings, watching together, switching user and signing out, all
  with the arrows.
- [ ] A page: `right` from its first button to the tick and the heart, and the middle
  key sets and unsets them.
- [ ] The player: `down` puts the line on the button to pause. Along the bar to
  subtitles, audio and the options; their lists open, pick and close with the arrows,
  and the line is on their button afterwards. `up` is the picture again, where `left`
  and `right` seek.
- [ ] A remote's keys for play, rewind and forward do that, once.
- [ ] On a desk, in the player: `tab` puts the line on the bar, and `up` and `down` are
  still the volume while it is not there.
- [ ] A phone held upright, in the player: the options begin with "Subtitles" and
  "Audio" where what plays has them.

## The selection is where the pointer is (0074)

Seen in pictures of the page in a browser without a window (home's cards, the list under
the face, Settings, a library with a wheel's turn made up in the page) and in a test of
the player's list. In no window of the programs themselves.

- [ ] Home, the keys on one card, the pointer moved over another: the white line is
  around the one under the pointer and around no other, and home's top says that one.
  An arrow key then goes on from there. Nothing scrolls for the pointer.
- [ ] A library: the same, and `enter` opens the card the pointer was last over.
- [ ] Keys or a controller with the pointer left lying over a card: the selection goes
  where they put it and stays there, until the pointer moves.
- [ ] The wheel over a library: the line goes with the card that comes under the pointer.
- [ ] The list under the face, "Filter", "Sort", a question ("Sign out"): one row lit, the
  one under the pointer, and the keys go on from it. The cards behind take no line
  meanwhile.
- [ ] A search: typing, with the pointer over a card found, goes on into the field.
- [ ] The player's lists (audio, subtitles, options): one row lit, the one under the
  pointer.
- [ ] Settings: one row lit, the one under the pointer, with what it does beside it. The
  pointer over a section's name lights it and does not show the section until clicked.
- [ ] Blit, given a folder: one row lit, the one under the pointer.
- [ ] The form to sign in: the pointer over a face or a server takes the keys out of no
  field.

## No keys offered, and the turn button (0085)

Tried in the emulator and the simulator. A phone in a hand, never.

- [ ] The app on a phone, its own turning switched off, held upright: play something,
  touch the picture, touch the sign at the bar's right end (a phone and an arrow). The
  screen stands on its side with the whole bar; either side up as the phone is held, on
  Android. Touch it again: upright. Turn, then go back: the grid is upright.
- [ ] The same with the phone's turning free: nothing odd when the phone is turned by
  hand while the button has it on its side; on an iPhone, "Turn back" while held on its
  side stands it upright until the phone is moved (known).
- [ ] On a television and on a tablet: no such sign on the bar.
- [ ] In the apps and in a phone's browser: no "Keyboard shortcuts" in the list under the
  face nor in the player's options, and no key after a button's name. On a desk, in a
  program and in a browser: both rows still there, and `?` still shows the keys.

## A phone held upright (0086)

Tried in the emulator, the simulator and a browser without a window. A phone in a hand,
never.

- [ ] The app on a phone, upright: a narrow margin at the sides, and the bar along the
  bottom (0087, below).
- [ ] Rows show two cards and a part of the third (three posters and a part), go along
  under a finger without the page going up or down with them, and have no arrows over
  them. A library is three posters across.
- [ ] A film's page: "Play" across the screen, the marks under it, everything under
  that reachable by drawing the page up.
- [ ] Settings: every row whole with what it is set to; "Subtitles" has the line of
  them over the rows, and it changes as the rows are set.
- [ ] Turn the phone on its side with its turning free: the wide layout, and upright
  again the narrow one, wherever in the program that is done.
- [ ] In a narrow window on a desk (a browser's, made narrow) the top bar is gone and
  the bottom one is there; made wide again, the top one is back with every name.

## Nothing selected under a finger, a bar along the bottom (0087)

Tried in the emulator and in a browser without a window. A phone in a hand, never; the
iPhone app and a television, not at all.

- [ ] The app on a phone: home drawn up and down with a finger, and a row drawn along.
  No white line anywhere, and home's top stays what it was.
- [ ] A card touched opens its page; nothing else on the way was lit. Settings drawn up
  and down: no row lit, and a row touched says under its name what it does.
- [ ] The bar along the bottom, upright: "Home", "Libraries", "Search", "More". The one
  the user is at is white with three blocks over it. Above the phone's own line for
  going home, not under it.
- [ ] "Libraries" brings a list of them up from the bar; one touched goes there, and
  the list then has a tick at it. A touch beside the list puts it away.
- [ ] "Search" from inside a library: the field, with the phone's keyboard; back from
  it is home. "Home" touched at home goes to its top.
- [ ] A film's page: a round sign at its picture's top left goes back, as the phone's
  own back does.
- [ ] "More": the list comes up from the bar. On a film's page it has "Play from the
  start"; at home it has no row about a card.
- [ ] In a group ("More", "Watch together", "Start a group"): the bar has the group's
  sign, lit, before "More", and touching it lists what to do about the group.
- [ ] Settings, upright: its sections ("Playback", "Subtitles", "General") are a bar
  along the bottom, a sign over each; one touched shows its rows and is lit. Blitfin's
  own bar is not there, and the sign at the top left goes back.
- [ ] The phone on its side: the bar across the top again, Settings' names along its
  top, and still no white line under a finger.
- [ ] A keyboard or a controller joined to the phone, one press: the white line is
  there. Up from the first row and down past the last are on the bar along the bottom,
  left and right go along it, enter on "Libraries" lists them. One touch, and the line
  is gone again.
- [ ] A laptop with a screen to touch: a touch takes the white line away, the pointer
  moved brings it back.
- [ ] A television (the Android app, a remote): the white line is there from the
  start. Not tried anywhere: if it is not, say so.

## A phone's screens after the review (0088)

Tried in a browser without a window, as a phone. A phone in a hand, the emulator and the
iPhone app, not at all for this.

- [ ] The player, upright and on its side: a touch on the picture brings the controls
  and what plays goes on; a second touch puts them away; the sign in the bar pauses.
- [ ] Its bar has a step back and a step forward beside the pause; the line is easy to
  take hold of with a thumb, and the buttons are not pressed for one another.
- [ ] Subtitles on, upright, the controls up: the line stands over the seek line, not on
  it. With a size other than the first picked the letters are no bigger than sideways.
- [ ] The phone's own back (the swipe, or the button): goes back, and no white line
  comes with it. A keyboard's arrow brings the line, and back after that leaves it.
- [ ] A library: two signs at its head's end. The first lists what narrows it and has a
  green ground while something does; the second lists the orders. How many there are
  is under the library's name.
- [ ] A playlist: a list downward (0089).
- [ ] A film's page and a season's: the first row shows without drawing the page up.
  Drawn up, the way back stands in a band with the page's name, and nothing shows
  through it.
- [ ] A list from the bar ("Libraries", "More", "Filter"): the rest is darker behind it,
  and a touch there puts it away.
- [ ] Settings: every row says under its name what it does, without being touched.
- [ ] "Switch user", with somebody offered: the fields and "Sign in" are not faded.
- [ ] A list drawn with the thumb at the right edge goes with the thumb and does not
  jump.

## Size, back, lists and waiting on a phone (0089)

Tried in a browser without a window, as a phone. A browser's own button cannot be
pressed there: the first three are the ones nothing has tried.

- [ ] In a phone's browser (Chrome, and Safari on an iPhone): open a film's page, then
  the browser's back, by its button and by the edge. It is home again, and the page is
  not left. From home, back leaves the page.
- [ ] The same from: a library and a film in it (twice back), the list of libraries
  open (the list goes), Settings (and with a list open there), the player (the film's
  page again, and it has stopped playing), the code's screen (the form again).
- [ ] A page opened with `?item=` plays at once: what does the browser's back do from
  there, before anything was touched? (It may leave the page: Chrome's rule.)
- [ ] On a desk, in a browser: `escape` from a film's page, then the browser's back:
  it does not go back twice. The browser's forward does nothing.
- [ ] Settings, "General", "Size of everything" on a phone held upright: each of the
  six is bigger than the one before, and at the biggest nothing is cut off or under
  the bar: home, a library, a film's page, the list of more, Settings itself, the
  player's lists.
- [ ] The same in the Android app and the iPhone app.
- [ ] A season's page upright: its episodes one under the other, each saying how long
  it is and what it is about. A touch plays. With keys or a remote: down goes row by
  row and the page goes along; the row is never under the bar or the band.
- [ ] A playlist upright: the same list.
- [ ] "Use a code from another device" at a server that is slow or switched off: the
  code's screen at once, empty boxes, "Asking the server for a code.", and "Give up"
  works. With a server that answers: the code, and "Waiting to be let in."
- [ ] "Sign in" at a slow server: the mark moves beside "Signing in…".

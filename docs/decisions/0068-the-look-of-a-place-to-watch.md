# 0068: The look of a place to watch

Status: accepted (2026-12-25); the player's lists are no sheet beside the picture since
0078, but a panel over the controls. The owner, after ADR 0067's screens: "menus and design is
still terrible. Design everything like a webapp, with proper branding and all, then
translate the visuals into our app". Asked what was wrong: "No identity, Flat and empty,
Bare text rows, Parts don't match", and "no "wow" factor, like if we are scrolling a
netflix or similar web platform". Asked what it should be: "A finished product, Made for
the TV". Asked what to keep: "Nothing is fixed". Where an earlier decision says how a
thing looks, this one holds; what a thing does stays as it was decided, but for home and
an item's page, below.

## Decision

- **The look is drawn as a page first**, in `design/`: every screen of both programs, with
  made-up names and pictures, in a browser. It is where the look is tried and changed; the
  programs follow it. `python3 -m http.server` in that folder shows it.
- **A brand.** Each program has a mark of square blocks, as its icon has (Blit's a
  triangle that plays, Blitfin's a fin), and its name written beside it. One colour is the
  brand's, a yellow green (`theme::VOLT`): the mark, how far a thing was watched, what is
  on. What is selected has a white line around it, a gap away, and the one button a
  screen is about is white: both to find from across a room, on a ground that is nearly
  black. Nothing else has a colour but what went wrong and a favourite's heart.
- **A typeface of its own, brought along.** Everything is written in Archivo
  (`theme::FONT`), whose files are in `crates/app/fonts/` and inside the programs (SIL
  Open Font License, its text beside them): three weights, a narrow heavy cut for names
  in capitals (`parts::title`), a wide heavy one for the programs' own names. A name
  then looks the same on every system, and a page in a browser has bold: this takes the
  place of what ADR 0055, 0057 and 0066 say of one weight there. What Archivo has no
  letter for is the system's to draw, and on a page the font that was there before
  (IBM Plex Sans), which has more writings.
- **Parts that match.** Screens are put together from `app::parts`: the mark, buttons (a
  white one, glass ones over a picture, plain ones, a red one for what cannot be taken
  back), round signs, the line around what is selected, panels with rows that have a sign,
  a name and what is set, a switch, chips, what darkens a picture under words. A sign is
  an `app::Icon`, a drawing in `crates/app/icons/`, in the colour it is given.
- **Blitfin, as the platforms people know lay a library out.**
  - A bar across the top: the name (to home), "Home" and the libraries, a search, and the
    face of who is signed in. Over a picture it lets the picture through; over what
    scrolled up under it, and over a library, it is solid.
  - Home begins with what the selection is on, across the window: its picture, its name,
    what is known of it, "Play" and "More info". Under it the sections are rows that go
    sideways, one under the other. Up and down go from row to row and keep the place
    along it, left and right stop at a row's ends. An item's page is laid out the same.
    This is what a television's own screens do; a server of one's own has nothing to
    feature but where one is.
  - A library is its name, how many it has, "Filter" and "Sort", and a grid of posters
    with their names under them.
  - An item's page: its picture across the window, its name, its rating, year, length and
    kind in one line, what it is about, who made it, and its buttons, the first white.
  - The list of more hangs under the face, with who is signed in and where at its head.
    What narrows a library and what orders it hang under their chips. A question (sign
    out, mark all of a series) is asked in the middle of the window, the rest darker
    behind it, its answers side by side.
  - A face is five blocks by five, mirrored, in a colour of its own, both made from the
    name: nobody's picture is fetched for it.
- **Signing in** has the form at the right and, where the window has room, a wall at the
  left: the brand and what the program is for, or, once somebody signed in from here,
  "Who is watching?" and their faces to go back to. A code is shown a box to a character.
  The board of keys is docked along the bottom with the one field that is typed into
  above it.
- **The player** darkens the picture's top and bottom for the name and the controls, has
  the seek bar on a row of its own above the buttons, and its lists come in from the
  side, from top to bottom, in parts with names.
- **What a controller's buttons do** stands in a band of its own under the cards, not
  over them, on the form to sign in too, where the size of things is at the band's end.
  The band says it once: a button on the screen has a cap only for what the band does
  not say (to sign in, a code, a page's marks, where the cap stands beside the round
  button).
- **The ground takes after the picture.** Under a picture that goes across the window
  (home's, an item's page's) the ground, the bar and what the picture fades into have a
  seventh of the picture's own colour in them (`theme::tinted`, from the blur the server
  sends with a picture, so it is known before the picture is).
- **One thing looks selected.** The white line is where the keys are: not around a card
  while a list or a question is open over it, and what opened a list is lit, not ringed.
  On the form, while somebody to go back to is lit, the fields and buttons stand back
  and no caret blinks.

## What it leaves out

- A name in another writing than Archivo has (Cyrillic, Greek) is drawn in the font that
  stands in, not in the narrow cut: lighter and wider than its neighbours on a page.
- The typeface was looked at in a browser, and the Mac's own text system was asked for
  each cut without a window and found it. Not looked at on Windows at first, where the
  system may take the narrow and the wide cut for faces of "Archivo" and not find them
  by their own names. It does (2026-12-26, `docs/windows-runs.md`): Windows reads a
  width out of a family's name, files "Archivo ExtraCondensed" and "Archivo
  SemiExpanded" under "Archivo", and GPUI asks for a family at its usual width only, so
  names and the programs' own came out thin, in the system's font. Asking by the full
  name finds nothing either. The two files now say a family of their own that names no
  width, of one face as wide as its family is ("Archivo Titles", "Archivo Wordmark";
  `crates/app/fonts/name_cuts.py` writes that into them and nothing else, and a test
  holds the files to the names asked for). The licence reserves no name.
- GPUI blurs nothing behind a panel and spaces no letters: panels are solid, and names in
  capitals stand as the font sets them.
- The page's row of letters beside a library is not built: the list of letters there
  already is. The page shows that list too since 2026-12-26, and no row of letters.
- A series' page has its seasons in a row under its words, and a season's its episodes,
  each by its number; the page's first button plays the episode that comes next and says
  which ("Play S1:E1", "Resume S2:E4"): for a series the one the server names
  (`/Shows/NextUp` with the series), for a season the first not seen. It says "Seasons"
  or "Episodes" and goes in, as before, only where nothing is left to go on with. Such a
  page asks the server twice more than another. Added after the first look.
- Home's top says the year, the length and what the item is about at once, and how it is
  rated, for whom, that its picture is 4K or of a wider range of light, and its genres
  once the selection has rested on the card for a third of a second: the server is asked
  for that card in full then, once while the program runs. A page's line under its name
  is the same one (`facts_line`).
- An independent look at the pictures (Impeccable's reviewer) asked for more than was
  done at first. Done since: an episode plays under its series' name, with which episode
  it is on the line beneath, and how it comes ("converted by the server") is said beside
  "Quality" in the list of options, which is what changes it, not under the name (where
  docs/decisions/0057 had it); "Play from the start" in the list of more stays whole,
  and what it is of comes after it and is cut short there. Not done: names for the parts
  of the list of more, since a television's window at twice the size is 540 points high
  and the list's ten rows fill it; lines part them. People on a page are round faces,
  the server's picture of them or the one their name makes, with the name and the part
  in the middle under each. What else is known of an item stands at the page's foot
  under "About", as the programs people know have it there: who directed and wrote it,
  the studio, how fine the picture is, the languages of its sound and of its subtitles
  (the last four from the item in full: `Studios` and `MediaStreams`). Not as a column
  beside the words, which would stand on the bright part of the picture. No card is
  there, so one more `down` from the page's last row brings it into view. Blit's list of
  files says how big each file is at its row's end, and beside the folder's name how
  many folders and files it holds. A search shows what it found a kind to a row, as home
  has its rows: "Movies", "Shows", "Episodes", an episode by a picture of it and not cut
  to a poster's shape. Each kind is asked for by itself and the first 24 of it are
  shown, by name, which is what the server's own page does; who wants the rest types
  more. Its field has something to click that empties it. The bar keeps neither the
  sign for a search nor the face there: the first would do nothing, and the list under
  the second takes keys that a search types. At home's top the picture and the words of
  another card come in over a fifth of a second, the picture over the one before it,
  which stays under it meanwhile, so that nothing goes dark between two cards. Nothing
  of that list is open any more.

## How it was checked

By pictures of scripted runs on a Mac, against the page's own: Blit's start, its list of
files and the player with each of its lists; Blitfin's form (empty, filled in, with
something missing, with somebody to go back to, with a code, with the board of keys),
home at rest and by controller, a library of three and of 120, what narrows one, the list
of more, the question before signing out, a search, a series, a season, an item's page
with its people. The page in a browser signs in, opens a library and plays
(`web/smoke.mjs`), and its form, home, a row, the list of more and an item's page were
looked at (`web/look.mjs`). Not by hand on a television. On Windows on 2026-12-26
(`docs/windows-runs.md`): Blit's start and its list of files, and the typeface. On Linux
on 2026-12-26 (`docs/linux-runs.md`): Blitfin's home, a search, the list of groups and the
player, Blit's list of files and its player with the subtitles' list, all three cuts of
the typeface among them.

2026-12-26: the page was brought level with the programs where the programs had gone on
without it. Its list of more is the one they have (the search first, what a library has
to do, what is done to the card the selection is on, watching together, what is set, who
sits here, a line between the parts and no names over them; the switch for surround sound
is the player's, not this list's). What narrows a library is one list, "Filter", whose
first row takes all of it away and whose others lead on and say how each is set; the
genres, the orders and the letters are lists under what each is of, in the programs'
words ("any genre", "by name", "27 in all"). A library's name has the way back before it,
and its chips say "Filter" and "Sort". Pictures of the page beside pictures of the page
build of the programs (`web/look.mjs`, a browser without a window) were compared for
each. `DESIGN.md` at the root says the system as built: its colours, its type, its
parts and what not to do with them. Writing it found the red button that signs out
the one button that did not answer the pointer; it does now (`WRONG_OVER`,
`WRONG_PRESSED`).

What the page still shows and the programs do not, each of them open, to build or to
take off the page: a film's name on its poster in the narrow cut, with "NEW" and a count
of what is not seen on it (the programs have the name under the picture, and
`parts::fresh` and `parts::count` that no screen uses); "See all" beside a row's name;
blocks at home's top that say which of three items it shows (the programs show there
whatever card the selection is on); a wall of posters beside the form to sign in (the
programs have the mark, big); episodes as a list down the page (the programs have them
as a row of cards); in the player the name and what it is about over a paused picture,
the time left instead of the whole, and a picture on the card that says what plays next;
a second, smaller line in the rows of the player's lists; the board of keys as a panel
in the middle (the programs have it as a band along the bottom).

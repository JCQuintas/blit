# 0087: Under a finger nothing is selected, and a narrow window's bar is along the bottom

Status: accepted, 2026-12-27. Tried in the SDK's emulator (Android 16, 411 points wide)
and in a browser without a window. Not on a device, not in the iPhone app, not on a
television.

## Context

From the app on a phone, the day 0086 laid the screens out for one:

> the behaviour where scrolling with touch changes the focus/section is very bad. There
> is no need for a selection in mobile/touch.
> Also add a bottom bar on mobile. As the top bars are bad.

Two things, both of them 0086's and 0074's doing.

**The selection followed the finger.** 0074 puts the selection under the pointer: a card
or a row the pointer comes over is the one lit, so that one thing is lit and not two.
GPUI makes a touch into the pointer's events, so a finger that draws a screen along is a
pointer over one card after another. The white line jumped from card to card under it,
and at home the top, which is about the selected card, changed its picture and its words
while the page was only being scrolled.

**The bar across the top** had, in a narrow window, the mark, a line of the libraries'
names to draw along, the search and the face: far from a thumb, and most of the names
out of view. 0086 had looked at a bar along the bottom and left it for "somebody who
uses it on a phone" to ask for.

What the programs people know do (0067's rule). On a phone Netflix, Disney+, Prime
Video, YouTube and Jellyfin's own app have a bar along the bottom with three to five
places, a sign over a word each, and nothing that looks selected: Android calls it touch
mode, in which no view has the highlight until a key is pressed, and iOS draws its ring
only for a keyboard that is joined. Their lists come up from the bottom.

## Decision

### Nothing is selected under a finger

`app::parts::selecting(window)` says whether there is a selection to see, from what GPUI
knows was used last (`Window::last_input_was_keyboard`, `last_input_was_touch`):

- Where a finger is the pointer (`platform::by_finger()`, a phone and a tablet): only
  while the last thing used was a key. A controller's button comes as one, so a keyboard
  or a controller joined to a phone has its selection from the first press, and loses it
  at the next touch.
- Everywhere else: always, but not after a touch (a laptop with a screen to touch) until
  the pointer moves or a key is pressed.

A screen asks it at the top of its `render`, which is where the parts get it from: the
white line (`parts::ring`, `ringed`) is not drawn and a row of a list (`parts::row`) is
not lit. And every `on_hover` that took the selection for 0074 asks it first, so what a
finger passes takes nothing. That is all five screens: Blitfin's grid and pages, the
form to sign in, Settings, the player's bar and lists, Blit's list of files.

What depended on the selection, in Blitfin:

- **Home's top** is about the selected card. With no selection it is about home's first
  (`Browse::featured`), and stays that while the page is drawn along.
- **A card** has no white name and no sign for more about it.
- **The list of more** has its rows about a card ("Play from the start", "Play next",
  "Play last") only on an item's page, where they are about the page's own: nothing says
  which card they would be about elsewhere.
- **Settings** still says under a row's name what it does, for the row touched last,
  without the plate behind it.

### A bar along the bottom

In a window under 640 points wide (`app::size::NARROW`, 0086's) Blitfin has no bar
across the top. `Browse::tabs` is a bar along the bottom, 56 points high, in the flow of
the screen and not over it, with `parts::tab`s that share its width:

- **Home**, which at home goes to its top.
- **Libraries**: all of them as one place, which brings the list of them
  (`Pick::Libraries`: a row to a library and none before them, the one the user is in
  ticked). A server has any number of libraries, and a bar has room for five things.
- **Search**: a place here, not a way further in. It is come to from home, so back from
  it is home, and touched again its field has the keys.
- **The group's sign**, lit, between the last two while in one (0071): what to do
  about the group.
- **More**: the face, and the list of more.

The one the user is at is white and bold with the three blocks over it: "Libraries"
anywhere inside one, "Search" while searching.

With it:

- **A list comes up from the bar** in a narrow window, as wide as the window less 12
  points at either side: it is what opened it, or is near the thumb that did.
- **An item's page** has its way back as a round sign over its picture's top left. The
  bar across the top had none either, but had a mark that led home.
- **Nothing is left at a screen's top** for a bar that is not there (`under_bar`).
- **The keys and a controller** have the bar as they had the other (0081):
  `bar_items()` is its four or five, a run says `bar=libraries`. It is come to by `up`
  from the first row and by `down` past the last, and left by either.
- **The board of keys** a controller types a search with stands over the bar, and its
  keys narrow to the window.
- **The bar across the top** is what it was before 0086 in a wide window, with 0086's
  line of names that goes along. Its narrow form is gone.
- A search that is asked for while searching is the same search (`Browse::search`): the
  list of more, which the bar opens there too, has "Search" as its first row.

`design/` has the bar, the list of libraries (`#/home?libraries`) and a page's way back
for a page under 640 pixels wide, and draws no selection where the pointer is a finger.

## Not taken

- **A place in the bar for each library.** Their number is the server's.
- **The bar along the bottom in a wide window**, a phone held on its side: that window
  is low, and the bar across the top is over the picture there, not under it.
- **The bar going away while the page is drawn down.** It is 56 points.
- **A selection that stays where a touch was**, for a keyboard to go on from: a touch
  opens what it touches.

### Settings' sections too (the same day)

Asked after the first of it was in:

> did you also change the settings to also have parts in the bottom bar?

It had not been: Settings kept its sections' names along its top, the one bar across a
top that was left. In a narrow window they are a bar along the bottom now, as Blitfin's
is there and as high: `parts::tab`s that share its width, a sign over each name
(`Section::new` takes the sign: play, subtitles, options), the one that shows white with
the three blocks. Both programs' Settings, which is one screen.

For the keys and a controller the names are past a section's last row as well as before
its first (`around`), and up from them is the last row; `tab` and a controller's upper
buttons go from section to section as before. The two signs for those buttons, which
stood beside the names, are left out there: the bar is all names.

Settings does not have Blitfin's bar under it. It is a screen that is gone into and
come back from, with its way back at its top left.

| Run | Result |
|---|---|
| `cargo test`: `names_along_the_bottom_are_past_the_last_row_too` | down from the last row is on the names, up from them the last row |
| a browser without a window, as a phone's, 412 by 915: Settings from the list of more, each name touched | "Playback", "Subtitles", "General" along the bottom, the one touched lit and its rows shown; no row lit |
| the same with a pointer and keys, 500 by 800: up, right, up, down, `tab` | the line around "Playback"; "Subtitles" and its rows; its last row, "Position"; the names again; "General" |
| the same with a pretend controller: down four times, right, the right upper button, up | the line around "Playback"; "Subtitles"; "General"; its last row |
| 1280 by 720 | as before: the names along the top |
| the design page as a phone's: Settings, and its "Subtitles" | the bar with a sign over each name; at 1440 by 810 as before |

## Known to be missing

- A television. Its WebView has no screen to touch, so `by_finger()` should say no and
  the selection be there from the start, as it is on a desk. No television's image is
  installed here to try it on.
- An iPad with a pointer joined is `by_finger()`: the pointer selects nothing there.
- Under a finger "Play from the start" of a card is reached from its page only.
- Home's top is about its first card under a finger, and nothing changes that by touch.
- The phone's own keyboard covers the bar while it is up.
- A controller's line along the bottom of a narrow window is wider than the window
  (before this too).
- The iPhone app was not built for this: the page is the same one, and the bar stands
  inside what 0083 leaves of the screen.

## How it was checked

| Run | Result |
|---|---|
| the gate (`cargo fmt`, `clippy`, `test`, and `clippy` for a browser and for Windows) | clean, 379 tests |
| `cargo test`: `the_list_of_libraries_has_the_libraries_and_no_row_before_them` | the list of libraries has a row to a library, and its last row is the last of them |
| emulator, phone, upright: home, drawn up and down and a row along | no white line; the top stays about the first card; the bar along the bottom, "Home" lit |
| the same: "Libraries" | the five of the test server come up from the bar; "Stacks" is its 120, three across, "Libraries" lit; the list again has a tick at "Stacks"; "Movies" from it |
| the same: a film touched, the sign over its picture | its page with the bar under it; back in the library |
| the same: "Search", a word typed on the phone's keyboard, the phone's back, "More" | what was found, a kind to a row; the keyboard away; the list of more up from the bar |
| the same: arrow keys as a joined keyboard sends them (`adb shell input keyevent`), then a touch | the white line on the first card at the first press; up twice is on "Search" in the bar, right and the middle key open the list of more with a row lit; the touch takes the line away |
| a browser without a window, as a phone's, 412 by 915 | as the emulator; Settings drawn along has no row lit, and a row touched says what it does; the form to sign in has no line |
| the same with a pretend controller | no line until a button; then the card, the bar by up, "Search" by two to the right and accept, with the board of keys whole over the bar |
| the same with a pointer and keys, 500 by 800 | the bar along the bottom; the pointer lights what it is over; down past a library's last row is on the bar |
| the same: "Search", then "Search" from the list of more, then back | home |
| 1280 by 720 with a pointer and keys | as before: the bar across the top, the pointer and the keys select |
| the design page as a phone's, 412 by 915: home, the list of libraries, the list of more, in a group, a library, an item, the search | the bar with the place lit, the lists up from it, the sign over the item's picture; at 1440 by 810 as before |

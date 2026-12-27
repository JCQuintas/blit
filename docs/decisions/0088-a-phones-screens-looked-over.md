# 0088: A phone's screens, looked over: what a finger gets

Status: accepted, 2026-12-27. Tried in a browser without a window: as a phone (412 by
915 and 360 by 740 points, touched), as a narrow window with a pointer and keys (500 by
800), with a pretend controller, and wide (1280 by 720). Not in the emulator this time,
not on a device, not in the iPhone app, not on a television.

## Context

After 0086 and 0087 the owner asked: "use the ui/ux skills to check ifthere are other
improvements that are needed for narrow screens".

Every screen was pictured as a phone held upright, 39 pictures, signed in to the test
server. Two readings of them:

- Impeccable's critique, its rubric alone, by an agent given the pictures and the source
  and nothing of what was already thought. Nielsen's ten came to 25 of 40 for the phone:
  lowest where a finger is treated as a pointer (control and freedom, consistency,
  recognition, efficiency, help: 2 each).
- ui-ux-pro-max's rules for touch: something to touch is 44 points at least and 8 from
  the next; what is fixed over a screen does not lie on what scrolls; back does what is
  expected of it.

What both found, most costly first:

| Found | Where |
|---|---|
| A touch on the picture paused. The controls go after three seconds and a finger cannot come over them, so to see the time was to stop the film | the player |
| The form to sign in was faded, fields and button, whenever somebody was offered: the look of something switched off | "Switch user" |
| A phone's own back brought the white line 0087 took away | everywhere |
| A row of Settings said what it does only once touched, and to touch a switch is to flip it | Settings |
| No step back or forward, a seek line 20 points high, buttons 2 apart | the player |
| Round signs of 40 and 32 points | back, search, a field's cross |
| A press in the strip at the right edge made a list jump, where a thumb draws it | the scrollbar |
| "Filter" and "Sort" only in the list under the face (0086 knew) | a library |
| An item's page was all picture: its first row began under the screen | a page |
| The way back lay on the words that came up under it | a page |
| One picture as wide as the screen to a row | a playlist |
| The line of subtitles stood on the seek line | the player, upright |
| A list from the bar had the screen as bright as before behind it | lists |

## Decision

### The player under a finger

- **A touch on the picture brings the controls, and the next puts them away.** It does
  not pause, and two do not fill the screen: the bar has a sign for each. So the players
  people know on a phone do it. A pointer's click pauses as before (the owner asked for
  that), and a pointer brings the controls by moving.
- **The two steps are back** wherever they fit beside what a narrow bar has, counted
  from the window's width: a finger has no arrow keys, and a line 250 points long is
  half a minute to a point in a film.
- **The seek line is as high as a button to hit** (`seek_bar::line_height`), drawn as
  it was along the middle of that, and the bar's buttons are 8 apart.
- **Subtitles' lines are counted by the picture's shorter side.** Browsers draw the
  letters a twentieth of that, whatever the rules say of its height: upright, three
  lines were less than the controls are high. The size picked is `5vmin` times the
  step, for the same reason.

### Big enough to touch

- `parts::sign` is never under a button's 44 points where a finger is the pointer; the
  drawing stays as big as it was. What stands beside one asks `parts::sign_room`.
- The scrollbar takes no touch there, and is half as wide: it says where one is.

### Back is not a key

The apps hand the phone's own back to the page as `escape`. To GPUI that is a key, and
0087 brings the selection back at a key. Now only a key other than that one does, until
the next touch (`parts::watch_back`, asked for once as a program starts, and
`parts::selecting`). A keyboard's `escape` after an arrow leaves the line where it is.

GPUI draws the window for a key before it says which key it was, so the rule cannot go
by what was last drawn: it keeps its own word of whether a key came, and asks for one
more drawing when that changes.

### The screens

- **The form** is faded only where somebody offered is lit, which under a finger nobody
  is. Its sides are `size::edge` in a narrow window.
- **Settings**: where nothing is selected every row says under its name what it does.
- **An item's page** in a narrow window has a top three fifths of the window high, not
  all of it less 120, and no scrim at its left: its words are along the bottom there.
  Once drawn up, its way back stands in a band of the ground's colour with the page's
  name, as the bar across the top is solid over what scrolled.
- **A library's head** in a narrow window ends in two signs, the filter's on Volt Wash
  while something narrows, and says how many it has under its name. Both stay in the
  list under the face as well: the keys and a controller get to them there.
- **A grid of wide pictures** is two across in a narrow window, and no more. (A list
  downward since: docs/decisions/0089.)
- **A list that came up from the bar** has the Veil over the rest.
- **The bar's names** are 12 points, the smallest the type has, and the face is as big
  as the signs beside it.

The design page has all of it at a phone's size. Its Settings had its rows afloat there:
they shared a class with the player's lists. They have their own now.

## Not taken

Each is something the review found, left for the owner to ask for. The first, the
second and the fourth were asked for next: docs/decisions/0089.

- **A browser's own back** in a phone's browser leaves the page. It takes an entry in
  the browser's history for each level and each open list: a piece of work of its own.
- **Episodes and a playlist as rows downward**, a small picture with its words beside
  it, as the design page has an episode. A season's episodes are a row that goes
  sideways, two and a third in view.
- **The alphabet as a grid** of squares, not 27 rows.
- **"Size of everything"** does nothing in a window under 640 wide: it is never drawn
  bigger than the window has room for, which there is once.
- **Settings' list of what a row can be** as a sheet from the bottom, as Blitfin's
  lists are.
- **A poster, not the wide picture,** across an item's page's top upright: a wide one
  shows two fifths of its width there.
- **Words under the marks** for watched and favourite on a page.
- **Blitfin's mark** somewhere on a phone's home, now that the top bar is gone.
- **The row "Search"** in the list under the face, which the bar has too: left, so that
  the rows stand where the keys are used to them.
- **A band that comes in slowly.** It is there from the first point the page is drawn
  up.

## Known to be missing

- The steps are offered by a sum of the bar's widths, not by measuring it.
- Subtitles upright stand in the black under the picture, not on it.
- Nothing here was tried in the apps: the page is the same one, and a phone's own back
  was tried as the key it comes as.

## How it was checked

| Run | Result |
|---|---|
| `cargo test` | 380 pass; `as_many_cards_as_fit_and_never_none` has the two across |
| Phone, a touch on the picture while a film plays | the controls come, the clock goes on; touched again they go; left alone they go after a few seconds |
| Phone, the bar's pause sign | paused, and the controls stay |
| Phone, subtitles on, the controls up | the line stands clear over the seek line |
| Phone, `escape` in a library | home, no white line |
| Phone, an arrow, then `escape`, then a touch | the line comes, stays, goes |
| Phone, a controller's press | the line, and the controller's legend |
| Phone, a library | two signs at its head; the first lists what narrows it; "120 items" under the name |
| Phone, a playlist | two across |
| Phone, a film's page and a season's | the first row in view; drawn up, a band with the name |
| Phone, "Libraries", "More", "Filter" | the rest darker behind each |
| Phone, Settings | every row with its sentence |
| 360 by 740 | home and a library fit |
| 500 by 800, a pointer | the signs at 40, the lit row alone says what it does |
| 1280 by 720 | as before: chips on a library's head, the bar across the top |
| The design page, 412 by 915 and 1440 by 810 | the phone's has all of the above; the desk's is as it was |

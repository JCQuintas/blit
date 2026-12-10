# 0035: Game controllers

Status: accepted (2026-12-10). Not in the plan: asked for on that day, "controller support as
well, all kinds/modes for all aspects". Read here as game controllers of every make, next to
the keyboard and the pointer, for every screen of both programs.

## Decision

- **A controller's buttons are keys to the window** (`crates/app/src/pad.rs`). The ways to
  move (the D-pad and both sticks) are the arrow keys. Every other button is a key of its
  own that no keyboard has: `padaccept`, `padback`, `padwest`, `padnorth`, `padlb`, `padrb`,
  `padlt`, `padrt`, `padselect`, `padstart`, `padls`, `padrs`. A screen says what a button does
  the way it says what a key does, with a binding in its key context, so GPUI's own rules
  decide what a button means while a list is open, on a page, or in the player, and a new
  screen gets its controller keys where it gets its keyboard keys.
- **Read with `gilrs`** (MIT or Apache-2.0), on a thread of its own, for both programs
  (`app::run`). It knows the makes through the mapping list SDL keeps, turns a D-pad that
  reports as an axis into buttons, and has a backend for Linux, macOS, Windows and the
  browser. On Linux it needs libudev to build.
- **Only while the window is in front.** A controller is not the front window's alone the
  way the keyboard is, and somebody playing a game must not be browsing here with it.
- **Buttons go by what they are for, not by what is printed on them.** Of the two lower
  buttons on the right, the lower one accepts and the right one goes back; on a controller
  that reports as Nintendo's it is the other way round, as on their consoles. The kind is
  told from the maker's number, else from the name, so a controller with a switch for how it
  reports is the kind it reports as. `BLIT_PAD_ACCEPT=east` or `=south` overrides that for a
  controller taken for the wrong kind.
- **A way to move that is held goes on by itself**, after 0.4 s and then nine times a second.
  A stick counts as pushed past 0.6 of its travel and as let go under 0.35.
- **What has no button is in a list.** In the grid the start button opens a list of what else
  there is to do there: search, go to a letter, genre, year, what is shown, the order, play
  from the start, sign out.

| Button | Player | Grid | A list in the grid |
|---|---|---|---|
| D-pad, sticks | left and right through what plays, up and down the volume | move | move |
| accept | pause, go on | open, play | pick |
| back | close a menu, leave full screen, leave | back | close |
| west | next subtitles | watched or not | |
| north | next audio | the page about it | |
| left, right bumper | previous, next in the queue | a page up, down | a page up, down |
| left, right trigger | ten seconds back, on | the first, the last card | the first, the last row |
| select | next quality | search | |
| start | pause, go on | the list of what else | close |
| left stick pressed | sound off, on | favourite or not | |
| right stick pressed | full screen | go to a letter | |

- **`pageup` and `pagedown`** came with it for the keyboard: three rows of cards, or eleven
  rows of a list.
- **Scripted runs press buttons too**: `pad:<button>` among `--keys`, with the names `up`,
  `down`, `left`, `right`, `accept`, `back`, `west`, `north`, `lb`, `rb`, `lt`, `rt`,
  `select`, `start`, `ls`, `rs`. It goes the way a real press goes from the reading thread
  on.

## Why not

- A table from buttons to the keyboard's keys per screen: a second place that has to know
  which screen and which list is open, and a button mapped to `w` would type a "w" into a
  search.
- SDL itself: a C library to build and ship for what one crate does.

## Verification

- `crates/app/src/pad.rs`: every button is a key GPUI takes and has a name; kinds from names
  and makers' numbers, a controller with a mode switch included; the two lower buttons change
  places for Nintendo and when told to; a stick becomes a way with slack between pushed and
  let go; a held way repeats after a while, once however late.
- `crates/app/src/window.rs`: in the test window a controller's presses do what the keys do
  (pause, steps, volume, sound off, along the queue, back), and the window knows whose
  buttons they were.
- Real runs on macOS, 2026-12-10, with scripted presses, read from the check's line:

| Presses | Result |
|---|---|
| from home: `rt`, `left`, `accept` | in Stacks, 120 items |
| `rb`; then `lb` | fifteen cards on (three rows of five); back on the first |
| `rt`, `right`, `up` | the last card, still the last, then a row up |
| `west`; again | "7 Hills" watched; not watched |
| `ls`; again | a favourite; not one |
| `north`; `back` | the page about it; the grid again |
| `start` | the list: Search, Go to a letter, Genre, Year, Everything, unwatched or favourites, Order, Play from the start, Sign out |
| `start` `back`; `start` `start` | closed, nothing changed |
| `start` `down` `accept`, `rb` `down` `down` `accept` | the letters, then on "Marble Bars" |
| `start`, to Genre, `accept`, `rt` `accept` | "Western", 11 items |
| `start`, to Order, `accept` | latest added first |
| `rs` | the letters at once |
| `select`; `back` | the search; the grid again |
| at home: `start` | Search, Play from the start, Sign out |
| in Movies: `accept` | the 4K movie plays |
| then `accept` | paused |
| then `right` `right` `rt` | at 29.96 s |
| playing: `down` three times, `ls` | volume 0.85, no sound |
| the long clip: `west`, `select` | Portuguese subtitles, 20 Mbps |
| playing: `back` | the grid, on that movie |
| an episode: `rb` | the next one, 2 of 4 |

## Not done, not verified

- **No real controller was used.** None is at hand, and the Mac's screen was locked. So that
  `gilrs` sees a controller, that its buttons arrive as the ones meant, and that kinds are
  told right from real names is not verified on any system; everything from the reading
  thread on is. See `docs/qa-checklist.md`.
- Typing: the sign-in form and the search take letters, and a controller has none yet.
- Nothing on screen says what a button does.
- The player's menus open by pointer only; a controller goes through tracks and qualities
  one by one, as the keys do. The seek bar is stepped along, not dragged.
- The triggers are buttons: how far one is pulled makes no difference.
- Every controller drives the one window; there is no telling them apart.
- Not on the web, where the same crate reads the browser's controllers, and not on Windows.
- Which button accepts is not among the settings, only in `BLIT_PAD_ACCEPT`.
- A held way goes on at one pace; in the player that is ten seconds nine times a second.

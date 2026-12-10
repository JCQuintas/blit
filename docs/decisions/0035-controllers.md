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
  from the start, sign out. On a page about one thing it has the search, play from the start
  and sign out, and the page's own line says what accept does in the button's name.
- **Letters come from a board of keys on screen** (`crates/blitfin/src/keyboard.rs`): four
  rows of ten and a row of five wide keys, a page of letters and digits and a page of signs,
  shift for one letter. The view that has the text owns the board; while it is open that
  view's key context has no bindings, so every key reaches its key handler, which asks the
  board first. A real keyboard goes on typing meanwhile. In the sign-in form accept on a
  field brings it; a search opens with it when a controller has been used in this run, and
  without it otherwise.
- **A line says what the buttons do** on every screen, once a controller has been used and
  not before, in the words of the controller used last: A and B, ✕ and ○, the Nintendo names.
  It names the buttons somebody would not guess, not all of them.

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

| Button | Sign-in form | Search | The board of keys |
|---|---|---|---|
| D-pad, sticks | up and down the fields | move in what was found | move over the keys |
| accept | the board of keys | open, play | type the key |
| back | | back | put the board away |
| west | | the board of keys | erase |
| north | | the page about it | space |
| left, right bumper | | a page up, down | shift, the signs |
| left, right trigger | | the first, the last card | the field before, after |
| start | sign in | | put the board away |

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
  buttons they were; the line about the buttons is there from the first press on.
- `crates/blitfin/src/keyboard.rs`: the board is gone over and stops at its edges, types what
  it is on, shift holds for one letter and the signs stay, the wide keys and the buttons'
  shortcuts do what they say, and every sign of the ASCII set is on one page or the other.
- `crates/blitfin/src/sign_in.rs`: in the test window a controller fills the form in with the
  board and sends it off, a real keyboard types meanwhile, and the ways go from field to
  field.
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
| in Stacks: `select` | the search, with the board |
| then `down` `down` `accept` | "z" searched for, "Zinc Bars" found |
| then `start`; then `west` | the board away, the ways move in what was found; the board again |
| "z", then `west` on the board | nothing searched for |
| "Sable b" typed, the capital by `lb`, the space by `north` | 2 found, "Sable Bars" first |
| `back`; `back` | the board away; out of the search |
| the search by `/` on the keyboard | no board |
| on the page about a movie: `start` | Search, Play from the start, Sign out; the page reads "A plays it" |
| then `accept`, "z" on the board | the search from there finds "Zinc Bars" |
| no settings: `accept` | the form, with the board, on the address |
| 167 presses: the test server's address, a name, a password; `start` `start` | signed in, at home |
| started again | at home without the form |
| `start`, the last row, `accept` | signed out, the form with address and name |

- **Seen in a window** on macOS the same day, once the screen was unlocked, in pictures the
  check took: the grid with its line about the buttons, a page down and the last card (the
  120th, past the first hundred fetched) in view; the lists of what else, of genres, of
  letters and of years, each on the row the presses went to, the years at their last row and
  the letters at "W" scrolled into view; the page about a movie; the player paused with its
  line under the title; the form with its line; the board of keys in the search and in the
  form, on its page of signs with shift on. Two flaws showed and were put right: the row a
  list is on was only as wide as its words, and the form's line read badly.

## Not done, not verified

- **No real controller was used.** None is at hand. So that `gilrs` sees a controller, that
  its buttons arrive as the ones meant, and that kinds are told right from real names is not
  verified on any system; everything from the reading thread on is. See
  `docs/qa-checklist.md`.
- The line about the buttons was seen in an Xbox controller's words only; the others are
  tested as text.
- The board of keys is pressed by a controller, not clicked. It has the ASCII signs and a few
  more, no letters with accents; a held way crosses it at the pace of everything else.
- A search that a controller opened in a run where the keyboard is used afterwards still
  comes with the board, until `back` puts it away.
- The player's menus open by pointer only; a controller goes through tracks and qualities
  one by one, as the keys do. The seek bar is stepped along, not dragged.
- The triggers are buttons: how far one is pulled makes no difference.
- Every controller drives the one window; there is no telling them apart.
- Not on the web, where the same crate reads the browser's controllers, and not on Windows.
- Which button accepts is not among the settings, only in `BLIT_PAD_ACCEPT`.
- A held way goes on at one pace; in the player that is ten seconds nine times a second.

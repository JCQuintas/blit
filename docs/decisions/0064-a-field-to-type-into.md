# 0064: A field to type into

Status: accepted (2026-12-24). The third change after the look through every screen that
ADR 0062 tells of: text. The form to sign in and the search took letters one by one at
the end of a line (ADR 0028), under the pointer of everything else.

## Decision

- **One field for text**, `app::field::TextField` (`crates/app/src/field.rs`), after GPUI's
  own example of one. The form's three fields are it, and the search's. Whatever is typed
  anywhere from now on is typed into one of these, not gathered from key presses.
- **What it has**, as fields everywhere have it:
  - A caret that moves: by a character (left, right), by a word (with option on a Mac, with
    control elsewhere), to the ends (home, end; command with left and right on a Mac). It
    blinks, and stays lit for a full turn after it moved or something was typed.
  - A selection: shift with any of those, the pointer held down and moved, twice on a word
    for the word, three times for everything, and the key for all of it. What is typed
    takes its place.
  - Taking away: the character before the caret and the one after (delete), a word back, and
    on a Mac everything before the caret.
  - The clipboard: copy, cut and paste by the system's keys. What is pasted loses its line
    breaks: a field has one line.
  - The system's ways to put characters together (dead keys, input methods), through GPUI's
    input handler; what is still being put together is underlined.
  - Text longer than the field moves under it, so that the caret stays in sight.
  - Something shown while it is empty: how an address is written, "Part of a name".
  - The pointer of a place to type, over all of it.
- **A password is dots**, one for each character. It is not copied and not cut, the system
  is told nothing of what it says, and it has no words to stop at, which would show where
  they are. **It can be looked at**: "Show" in the field, `cmd-e` (`ctrl-e` off macOS), and
  a controller's small left button, also while the board of keys is there, which has no
  other use for it. With a board of keys on a television there is no other way to see a
  slip. It is hidden again when the form is sent off.
- **Who has the keys.** In the form, the field they are on, unless something else there
  does: the row of what is offered, the board of keys, a code that is waited for. Left and
  right are the field's own then, up and down go from field to field as before. A click
  beside the fields takes nothing away.
- **The search has two places for the keys**: its field, and what was found. It starts in
  the field, where left, right, home and end go through the text and no card is lit. Down
  or enter go to what was found; up from its first row goes back; whatever is typed there
  goes into the field and takes the keys back with it. Putting the board of keys away
  leaves the keys on what was found. This is how a field with a grid under it behaves
  elsewhere (the ARIA "combobox with grid popup"), and what the arrows of a field and the
  arrows of a grid can both be had by. **Enter straight after typing no longer opens the
  first card**: it goes to it, and the next press opens.
- **In a browser** what is pasted comes from the browser's own event, since a page may not
  ask for the clipboard: the paste key is bound to nothing there. Pasting did nothing
  before. Letters outside ASCII and those typed with AltGr arrive now: the field takes
  what the browser says was typed, not what the form made of the key.
- **The form's buttons answer the pointer**: "Sign in", the line for a code and what is
  offered above the fields. Sent off, the button says "Signing in…" and is nothing to press.
- `unicode-segmentation` is named by `crates/app` for where a character and a word end.
  GPUI brought it already.

## Checked

- Tests: the field's own (typing at the caret, moving, selecting, words, the clipboard, the
  pointer, a password, an input method's calls), and the form's, which pass as they were
  written for the old field, with one more for the caret and for showing the password.
  `cargo test`: 312 pass.
- Scripted runs on macOS, with pictures: the form with a selection in the password, an
  address longer than its field, the password shown, and a controller's board typing where
  the caret was left. The search against the test server: typing, down and enter to what
  was found, up back to the field, a letter typed on what was found, the caret moved and
  typed at, backspace out of an empty search; and with a controller, the board, putting it
  away, moving, up to the field, the board again. A run says `keys=field` while the keys
  are in the search's field.
- The page, in Chromium and WebKit without windows: a letter outside ASCII typed, the caret
  moved and typed at, a selection, the password shown, and the pointer's shape read from
  the page: `text` over a field, `pointer` over the button, `default` beside them. In
  Chromium, text pasted with a line break arrived without it.

## Left

- **Nobody typed with a dead key or an input method.** The test makes the calls the system
  would make. `docs/qa-checklist.md` has it, per system.
- Not run on Linux or Windows: the keys with control there are as written and untried.
  Firefox was not run either: it did not load the unoptimized page from the test's server
  in time.
- No undoing, no menu under the right button, no dragging of what is selected, and holding
  the button down after two clicks does not go on by words.
- The system is not told that a password is being typed (macOS has a mode for that), and a
  password manager has nothing to fill: the fields are drawn.
- Tab does not reach "Sign in" or the line for a code: enter and shift-enter do them.
- The board of keys has no way to move the caret: its arrows go over its keys. Put away,
  left and right move it.
- In a browser, pasting while the keys are on the row of what is offered goes nowhere.
- Browsing has no tests with a window: what the keys do in the search was run by script.
- Still to come from the same look through the screens: browsing (what a button looks like
  pressed and while it works, bars that show how far a list goes, the pointer's back
  button, how small the window may get). Done in ADR 0065.

# 0047: Another client's remote: steps, keys, text and a message

Status: accepted (2026-12-11). Plan §6.4. ADR 0022 left out stepping back and on, the
commands that move around the screens, text to type and messages to show. The server's own
web client has a remote with exactly those on it, and offers each only to a client that
says it takes it.

## Decision

- **A step back and a step on** (`Rewind`, `FastForward` among the `Playstate` commands) are
  the step the arrow keys make, no further than either end (`Request::StepBack`,
  `StepForward`), asked as the other client, so an authority has its say.
- **The keys of the remote are pressed here as the keys that do the same**: up, down, left,
  right, select (`enter`), back (`escape`), page up and down, "go to search" (`/`), and the
  menu, which is the list a controller's start button opens. So a remote does what the
  keyboard does wherever the user is, lists and the search included, and nothing had to be
  written a second time. In the player that means what the keys mean there: left and right
  step, up and down are the volume. The menu does nothing in the player, where that button
  pauses.
- **Text is typed a key a character**, at the grid only: into the search when it is open,
  and as the grid's own keys when it is not, the same as typing on the keyboard. In the
  player every letter is a key that does something, so text is dropped there.
- **Neither keys nor text reach the form to sign in.** It can show while somebody is still
  signed in ("Switch user", ADR 0040), and a name and a password are nobody's to type from
  afar.
- **A message is shown over whatever the window shows**, heading and text, for as long as
  the sender says, no less than 2 s and no more than 60 s; 6 s when it does not say. A later
  message takes the place of an earlier one. It takes no key and no focus: nothing to
  dismiss, so nothing a controller needs a button for (ADR 0035).
- **What comes from outside is cut**: text to type to 200 characters, a message to 500 in
  all, both to one line with control characters made spaces; a time that is no number is no
  time.
- **The server is told** of the twelve more commands (21 in all), which is what makes other
  clients offer them.

Seen on the test server (12.4.0): `POST /Sessions/{id}/Message` arrives as a
`GeneralCommand` named `DisplayMessage` with `Header`, `Text` and `TimeoutMs` as arguments,
and a message sent without a heading arrives with the server's own, "Message from Server".

## Verification

2026-12-11, macOS, against the test server (12.4.0), a script as the other client, asking
the server the way its web client does.

| Check | Result |
|---|---|
| tests of reading | the two steps, the ten keys, text (cut, on one line, none when empty), a message (with and without a time, cut, none when empty) |
| live test | the server passes on a step back, a step on, two keys, text and a message, and each is read as sent; it lists 21 commands for this client |
| test of the player's window | a step asked from outside is the step of the keys, and stops at the end |
| at home; a message with 8 s | on screen at the end of the run, "Dinner", "In five minutes" (picture: a plate at the top, in the middle) |
| at home; down, down, right, select | the movie under the selection plays |
| at home; "go to search", then text | the search is open and has the text, one result |
| at home; the menu | the list of what else there is to do is open |
| a movie plays from 90 s; on, on, back; a message without a heading | at 111 s after 11 s; "Message from Server", "Phone for you" over the picture |
| a movie plays; back | at home |
| a movie plays; text "mmm" | plays on, not muted |
| a movie plays; the menu, then down | plays on, not paused; the volume one step down |

The marks these runs left on the server were put back.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- No real client of Jellyfin's was the other one: whether its remote shows these buttons
  for Blitfin was not seen.
- `GoHome`, `GoToSettings`, `ToggleOsd`, `ChannelUp` and the rest are not taken: there is
  no one key here that goes home, and no settings screen yet.
- Shuffle, repeat, the order of play and the quality limit cannot be set from another
  client.
- A message that is longer than the window is wide is wrapped, and one longer than the
  window is high is cut off by it.
- What the root view does with a key, text and a message has no test of its own: it takes
  a connection to a server to make one. The scripted runs above stand in.
- Run on Linux since, under sway (`docs/linux-runs.md`, at `87600f5`).

# 0028: A form to sign in

Status: accepted (2026-12-04). With it Blitfin starts without a command line: plan §6.1's
"manual URL entry", in its plainest form.

## Decision

- **When there is nobody to sign in as, or the server will not have them, Blitfin shows a
  form** (`crates/blitfin/src/sign_in.rs`): server address, user name, password, a button.
  It is filled in with what was tried, says what went wrong, and puts the cursor where
  something is missing; after a refusal that is the password, which went with the attempt
  and is not kept in the form.
- **Sending it off is the same sign-in as before** (ADR 0019): the root view makes the
  arguments a command line would have given and connects with them. What works is kept, so the
  next start needs no form.
- **The form has its own small text field**, because GPUI has none outside Zed's editor. It
  takes what is typed and what is pasted at its end, and backspace takes its last character.
  Tab and shift-tab go through the fields, enter sends, a click picks a field. Line breaks and
  other control characters are dropped.
- **It reads typed characters from key events** (`key_char`), not through the system's text
  input. That is why there is no composing of characters and no input method.
- **An empty password is allowed**; an empty address or name is asked for instead of sent.
- **Scripted runs can type**: `type:<text>` among the keys. The form's verdict prints the
  fields, never the password, and counts as failed: a scripted run that ends on the form did
  not get anywhere.

- **Signing out** (added later the same day): "Sign out" at the end of home's top line, or
  ctrl-shift-o there (since ADR 0057 under "More", and it asks first). The server is told (`POST /Sessions/Logout`), which makes it forget the
  token; the kept token and the user are removed from the store, the server staying in the
  list; then the form comes back with the address and the name filled in.

## Verified

- Tests, in GPUI's test window: typing goes to the fields in turn, backspace, both directions
  of tab, enter sends once and takes nothing more until the answer, the password is not kept,
  a refusal hands the form back with the cursor on the password; known fields are filled in
  and a missing name is asked for; pasting drops a line break, a click picks a field, the
  button sends, and no password is a password too. These tests also caught that the paste
  key, as first written, made the program panic at start.
- Blitfin on macOS with fresh settings and the local 12.4.0 server, typing through the script:

| Run | Result |
|---|---|
| start | the empty form, nothing wrong said |
| address, name, a wrong password | "the server rejected the credentials"; address and name stay, the cursor is on the password |
| then the right password | home |
| start again, typing nothing | home, on the kept sign-in |
| an address nothing answers on | "could not reach the server", with the address tried |
| sign in through the form, then ctrl-shift-o | the form again, address and name filled in; no token kept, the server still listed |
| start again after that | the form, with the address filled in |
| sign in, sign out, sign in again in one run | home |

A live test signs in, signs out, and finds the token refused afterwards.

## Not done, not verified

- **Nothing was typed by hand.** The scripted typing goes through GPUI's key dispatch; whether
  a real keyboard's characters arrive the same way on each platform was not tried.
- No cursor movement, no selection, no undo, no input methods or dead keys, no way to see
  the password. (All but undoing came with ADR 0064.)
- No list of the servers and users already known, and no switching between them other than
  signing out and in.
- The "Sign out" button was not clicked, only its key pressed.
- No finding servers on the network and no Quick Connect. (Quick Connect came with
  ADR 0038, finding servers with ADR 0039.)
- An address without `http://` or `https://` is refused as it is, not completed.
- The message for an unreachable server is long and technical.
- The password is a plain `String` on its way to the request; it is not wiped from memory.
- Run on Linux since (`docs/linux-runs.md`).

## A server that does not answer (2026-12-27)

From a phone: "trying to login with a code leaves me stuck, no code screen shows up",
and a long while later "the app updated saying the server didnt answer". Nothing
limited how long the first request waits, so an address that nothing answers at, and
that refuses nothing either, left the form saying "Signing in…" for as long as the
system waits: minutes on a phone.

The first request of every way in, the one that asks the server who it is (with a name
and password, with a kept sign-in, with a code), is given up after 15 seconds
(`network::FIRST_ANSWER_WITHIN`, `network::within`) and says what a request that
reached nobody says: "No server answered at …". A server that is there answers in far
less. The requests after it are not limited: by then the server has answered once.

| Run | Result |
|---|---|
| `cargo test -p blitfin network` | a request that never ends is given up on, with the words the form goes by |
| the app on the SDK's emulator (Android 16), a code asked for at `http://192.0.2.1:8096` | "Signing in…", and 16.5 seconds after the touch "No server answered at …" by the address, the keyboard back |
| the same at the test server | the code, at once, as before |

Why the phone's server did not answer is not known. Nothing gives up before the 15
seconds are over: while it waits the form takes nothing.

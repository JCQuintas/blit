# 0038: Signing in with a code (Quick Connect)

Status: accepted (2026-12-10). The "Quick Connect" of plan §6.1. Until now the form took a
name and a password (ADR 0028), which a controller has to type key by key (ADR 0035).

## Decision

- **The form offers a second way in that needs the address alone**: a line under the button,
  `shift-enter`, or `north` on a controller. The server is asked for a code, and the code
  takes the fields' place on screen: "On a device that is signed in to this server, open
  Quick Connect and enter" and the digits. Somebody who is signed in, in any client that has
  Quick Connect, types them there, and this one is in as that user.
- **The server is asked every other second whether the code has been let in**
  (`InitiateQuickConnect`, `GetQuickConnectState`, then `AuthenticateWithQuickConnect`, all
  three in the specification of 12.4.0 and now among the generated calls). Escape, or `back`
  on a controller, gives the code up: the asking stops and the form is back as it was.
- **The sign-in is kept like one made with a password**, so the next start goes straight in,
  and signing out ends it on the server.
- **What the server gives besides the code stays in the client crate** (`CodeSignIn`): it is
  this device's proof that the code is its own, it goes in the address of the asking, and
  nothing logs it or prints it. The code itself is not a secret: it is made to be read off
  a screen, and it lets nobody in until somebody signed in types it.
- **A scripted run prints the code** (`check: code=…`) when it is shown, so that whatever
  drives the run can let it in. Nothing else does.
- **What can go wrong is said in the form's own words**: a server with Quick Connect switched
  off "gives out no codes to sign in with"; a code that waited too long "was not let in in
  time". The form is the user's again either way.

## Why not

- Letting others in from here (typing somebody else's code into Blitfin): the other half of
  Quick Connect, and not in the plan. It needs a screen of settings that does not exist.
- Asking the server first whether it has Quick Connect (`/QuickConnect/Enabled`), to hide the
  line where it has not: one more request for every start of the form, and the address is
  often not there yet when the form is drawn. Asking for the code says the same.
- A socket instead of asking again and again: the server sends nothing about a code to a
  client that is not signed in.

## Verification

2026-12-10, macOS, against the test server (12.4.0, Quick Connect on, as it is by default).

| Check | Result |
|---|---|
| tests against recorded and made-up answers | a code and nothing else until it is let in; then signed in, and the next request carries the token; a server without codes and a code it forgot are told apart; what is this device's own does not show when the code is printed for debugging |
| live test | a second device asks for a code (six digits), is nobody, is let in by the first through the server's own call, and is then the same user with a token of its own; both sign out |
| test of the form | no code without an address; `north` asks with the address alone; the code takes the fields' place and nothing is typed or sent meanwhile; `back` gives it up; a click on the line asks too; a refusal brings the form back with the reason |
| in a window, fresh settings: the address typed, `shift-enter` | the code on screen, "Waiting to be let in" |
| the same with `north`, then `back` | the form again, the address still there |
| asked for, and let in by the test user from a script | at Home, 5 libraries |
| started again | at Home at once, with the sign-in kept |
| `start`, the last row, `accept` | signed out, the form |

The settings made for these runs were removed afterwards.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **Nobody typed the code into a real client.** A script made the server's call that such a
  client makes. Jellyfin's own web client was not used.
- The code's end was not waited for: that the server forgets a code after some minutes and
  what the form then says comes from a made-up answer.
- A server with Quick Connect switched off was not tried for real; that it answers as the
  test assumes is read from the specification.
- The line on the code's screen says "Escape gives it up" also to somebody holding a
  controller; the line about the buttons under it says theirs.
- `--server` still wants `--user` on the command line, so a script cannot start at the code:
  it types the address.
- (Finding servers on the network came with ADR 0039, several users and servers to go
  back to with ADR 0040.)
- Run on Linux since, under sway (`docs/linux-runs.md`, at `578edad`).

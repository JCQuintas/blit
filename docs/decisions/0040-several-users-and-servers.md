# 0040: Several users and servers

Status: accepted (2026-12-10). The "multiple servers & users" of plan §6.1. The store has
kept every server and user signed in to from the start (ADR 0019), and the program went back
to the latest. There was no way to be somebody else without signing out, and none to go back.

## Decision

- **Home says who is signed in**, at the far end of its line, and next to "Sign out" there
  is **"Switch user"**: also `ctrl-shift-s`, and a row in the list of what else there is to
  do, which is how a controller gets there (ADR 0035). It leaves the grid for the form and
  ends nothing: the sign-in stays kept, here and on the server.
- **The form offers who signed in from here before** and was not signed out, above the
  fields: "Signed in before:" and a box each, "name · server". Taking one signs in as that
  user at once, with the sign-in that was kept and no password. Whoever is in the fields
  already comes last, since it is the others that are asked for. Four at most.
- **What is offered is a row the keys can be on**, together with the servers found on the
  network (ADR 0039), which come after: up from the first field (or down from the last) is
  the row, left and right go along it and round, down is the fields again. Enter, `accept`
  or `start` on a controller, or a click takes what the keys are on. A server found goes
  into the address, as before. `north` (shift-enter) there asks that server for a code.
  This replaces the one key (`alt-down`, `west`) that ADR 0039 had for servers found.
- **The keys go to the row by themselves** when something is first offered, if nothing was
  typed where they are, no password is there and nothing is said to be wrong. So who
  switches, or starts where a server was found, has one press to make. What is typed goes
  to the field all the same, and backspace only goes back to it.
- **A kept sign-in that is used again goes to the front of the list** (`Store::used`), so
  the next start goes to whoever was here last, not to whoever typed a password last.
- **Signing out forgets one user.** If others of that server are still kept, the next start
  goes to the latest of them: they chose to stay signed in on this machine.
- A second user, `guest`, is on the test server for this
  (`spikes/fixtures/jellyfin_setup.py`).

## Why not

- A screen of its own to pick a user from: the form has to offer them anyway, for a start
  where nobody is the latest, and two places for one choice are one too many.
- Remembering that nobody is signed in after a sign-out, so that the next start asks: a
  marker to set in one place and clear in three. Add it when somebody shares a machine with
  people they do not want to be.
- Pictures of the users: nobody on the test server has one, and the names tell them apart.
- Forgetting somebody from the form: signing in as them and out again does it.

## Verification

2026-12-10, macOS, against the test server (12.4.0) with its two users.

| Check | Result |
|---|---|
| test of the store | a sign-in used again goes to the front with its server; again, or somebody unknown, changes nothing; the tokens stay where they were |
| tests of the form | nothing offered, nothing to be on; servers found take the keys while nothing was typed, not after; right goes round; `accept` takes a server and typing goes on with the name; up from the first field is the row, down the field again; a click takes the one clicked; typing on the row goes to the field, backspace only goes back; who was here comes first and whoever is in the fields last; enter there sends the form off with no password; `north` on a server asks that one for a code |
| in a window, fresh settings: the first user by name and password, then the second | home, `user="spike"`, then `user="guest"` |
| started with nothing said | home as `guest`, the latest |
| `ctrl-shift-s` | the form: both offered, `spike` first and lit, `guest` in the fields |
| and enter | home as `spike` |
| started again | home as `spike`: the one gone back to |
| a controller: `start`, the row before the last, `accept`, and `accept` on who is offered | home as `guest` |
| `guest` signs out | the form, `spike` offered and lit |
| started again | in as `spike`, the one still kept |
| `spike` signs out | the form, nobody offered, no token left in the settings |
| two made-up servers answering (ADR 0039), fresh settings | both offered, the keys on the first |
| `accept` on a controller; `right`, `enter` | the first server's address; the second's |
| one press on a controller: `north`, the code let in from a script | at Home as `spike` |

One of these runs pressed `accept` at home where the form was expected, and played the
long clip for a few seconds; the marks on the server were put back afterwards. The settings
made for the runs were removed.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **Two servers were not tried**: there is one test server. That a second server's users are
  offered and gone back to rests on the store's test and on the address being part of what
  is taken.
- A kept sign-in that the server no longer takes: the form then asks for the password, as
  it did, but the box stays offered until the form is shown anew.
- More than four who signed in before are not offered; the rest sign in by name, and need
  no password either.
- The server's name is what the server calls itself, which for one in a container is a row
  of letters and digits.
- Run on Linux since, under sway (`docs/linux-runs.md`, at `578edad`). No person has tried it with a real
  controller.

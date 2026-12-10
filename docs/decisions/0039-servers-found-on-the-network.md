# 0039: Servers found on the local network

Status: accepted (2026-12-10). The "server discovery on LAN (UDP broadcast)" of plan §6.1.
Until now the address had to be typed, which is the longest thing a controller types
(ADR 0035). With ADR 0038 a controller now signs in without typing anything.

## Decision

- **When the form shows, the network is asked once who is a server**: the text
  `who is JellyfinServer?` to everybody (`255.255.255.255`) on UDP port 7359. A server answers
  with its address, its id and its name. This is not in the OpenAPI specification; the
  answer was read off the test server (12.4.0), asked from inside its own container.
- **Those that answer within two seconds are offered above the address**, by name, in the
  order they answered: "Found on this network:" and a small box each. A click puts that
  server's address into the field, and typing then goes on with the user's name. For the
  keys and a controller it was at first one key (`alt-down`, `west`) that put the next one
  there; ADR 0040, the same day, made the boxes a row to move along and take from, together
  with who signed in before.
- **Nothing is filled in for having been found.** A name and a password go to the address in
  the field, and anybody on the network can answer the question, so which server it is stays
  for the user to say, and the address is in the field in full before anything is sent.
- **Less is believed than is said.** An answer counts only if its address starts with
  `http://` or `https://`, is at most 200 bytes and plain text; a name is cut to 32
  characters without control characters; one id is heard once; four servers at most are
  taken, and the listening ends after two seconds whatever arrives.
- **What is said is the client crate's** (`jellyfin::NearbyServer`, the question and the
  port), so the web target can read answers too if it ever gets them; **the socket is
  Blitfin's** (`nearby.rs`), a plain one from the standard library on a background thread.
- **`BLITFIN_DISCOVER=<address>:<port>` asks there instead**, for trying it out;
  anything else there (`off`) asks nobody. A scripted run (`--check`) asks only where it is
  told to, so that it shows the same on every network and sends nothing out by itself.
  `spikes/fixtures/discovery_answer.py` answers as servers do, on this machine only.

## Why not

- Filling the address in when exactly one server answers: one press fewer, and a password
  sent to whoever answered first.
- Using where the answer came from instead of what it says: a server behind a proxy or in a
  container knows its published address (its own setting), and the sender's address is not
  it. Jellyfin's own clients take what is said.
- Asking again every few seconds while the form shows: a server that starts later is found
  by showing the form again. Nobody asked for more.
- The rows as part of the form's up and down: the form's fields would need a second kind of
  place to be on. One key and one button do it. (Not so for long: see ADR 0040.)

## Verification

2026-12-10, macOS.

| Check | Result |
|---|---|
| the test server asked from inside its container (`bash`, `/dev/udp`) | answers `{"Address", "Id", "Name", "EndpointAddress"}`; recorded in the test with the address changed |
| tests of reading an answer | the server's own answer is read; what is not one, addresses that are not a server's, and names of no text are refused; a long name is cut |
| tests of asking, against a socket on this machine | the question arrives as written; two servers of four answers are found, the repeated one once; fifty answers end at four without waiting out the time |
| test of the form | nothing offered and nothing to take before an answer; two offered, the repeated one once, nothing filled in; `west` takes the first and typing goes on with the name; `alt-down` and `west` go round; a click takes the one clicked; four at most |
| in a window, fresh settings, two made-up servers answering on this machine | two offered, the address empty |
| `west` on a controller | the first server's address, its box lit, the cursor in the name; the line about the buttons says "X server found" |
| `alt-down` twice | the second server's address |
| a controller alone: `west`, `north`, the code let in by the test user from a script | at Home, 5 libraries, nothing typed |
| the real question to everybody on this network, once | sent without an error; nobody answered |

The settings made for these runs were removed, and the sign-in made in them was signed out.
The rows about `west` and `alt-down` are of the keys as they were then; the runs with the
keys of ADR 0040 are in its own table.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **No real server was found by Blitfin over a network.** The test server's port for the
  question is not published from its container, and what it says its address is, is one
  inside the container. On this machine a made-up answerer stood in.
- Only the one network the system sends the question out on is asked. A machine on two
  networks finds the servers of one.
- No IPv6.
- A packaged program on macOS will need to say why it uses the local network
  (`NSLocalNetworkUsageDescription`), and the system will ask the user once. Run from a
  terminal, it is the terminal's permission. Packaging is not there yet.
- A server that says an address nobody can reach, as one in a container does without its
  published address set, is offered all the same, and signing in then fails with what the
  form says about any address that does not answer.
- Several servers and users to pick from once signed in: came with ADR 0040.
- Run on Linux since, under sway (`docs/linux-runs.md`, at `8b13616`). The broadcast went out there without error too,
  and nobody answered it.

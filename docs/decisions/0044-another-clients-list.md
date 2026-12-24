# 0044: What another client sends plays whole, and can be added to

Status: accepted (2026-12-10). Plan §6.4. ADR 0022 played the one item a play request said
to start with and dropped the rest, and dropped "play next" and "play last" while something
played, for want of a queue to put them in. Since ADR 0025 and the playlists (ADR 0037)
there is one.

## Decision

- **A request to play now plays all it names**, in the order it names them, starting with
  the one it says and from where it says. The others start where the user left off in
  them, as in any list here.
- **"Play next" and "play last" while something plays add to what plays**: right after the
  item that plays, in the order sent, or at the end (`PlaybackCommand::Enqueue`, asked as
  the other client, so an authority has its say). While nothing plays they play now.
- **The source learns the items added** (`Playing::listed`), so that each starts where the
  user left off in it and counts for its series (ADR 0041) like the ones it began with.
- **What the server lists is what plays**: the items are asked about by their ids in one
  question and put back into the order sent; one the server does not list is left out.

Seen on the test server (12.4.0), and nothing Blitfin does: a series, a season's worth, a
playlist sent as one id arrives as the ids of what is in it, in order; and one episode sent
alone arrives with the episodes after it in its series. So "play last" of the first of two
episodes adds two.

## Verification

2026-12-10, macOS, against the test server (12.4.0), a script as the other client, asking
the server the way its web client does.

| Check | Result |
|---|---|
| test of the order | what was found comes in the order sent, as often as sent, without what was not found |
| test of the player's window | one added last and two added next, the second of them first: they play first, second, last |
| at home; play a list of three | "1/3", the first of them |
| the same, then next twice | "3/3", the third |
| a movie plays; one episode sent last | "1/3": the server sent it with the one after it |
| a movie plays; two sent next | "1/3" |
| a movie plays; one last, two next, then next once, and three times | the first of the two sent next, "2/5"; the one sent last, "4/5" |
| at home; a series as one id | "1/4", its first episode |
| at home; a playlist as one id | "1/3", its first item |

The marks these runs left on the server were put back.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- No real client of Jellyfin's was the other one.
- A list too long to ask about in one address (thousands of items) is not split up.
- Shuffle and "instant mix" requests are still read as nothing (ADR 0022).
- What plays is not shown to other clients as a queue: the server is told the item that
  plays, not what follows.
- Run on Linux since, under sway (`docs/linux-runs.md`, at `578edad`).

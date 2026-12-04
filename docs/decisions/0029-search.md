# 0029: Search

Status: accepted (2026-12-04). "Search with debounced queries" from plan §6.2.

## Decision

- **`/` in the grid starts a search**, at home or in any folder. It is a level like the others
  (ADR 0023), named "Search", with a box in the top line showing what is typed. Escape leaves
  it, as does backspace when nothing is left to take.
- **What is typed is the search.** While searching, the grid has another key context
  (`BrowseSearch`) in which only the arrows, enter and escape are bound, so the letters that
  mark things elsewhere (`w`, `f`) are just letters. The text handling is the same small one
  as the sign-in form's (ADR 0028): characters at the end, backspace.
- **The server is asked when the typing pauses** for 300 ms: movies, series and episodes
  anywhere whose name is like what was typed (`searchTerm` on the item listing, recursive), by
  name. Typing again before the pause is over drops the wait; nothing is asked for an empty
  box.
- **Results behave like any level's cards**: a series opens, a movie or an episode plays, by
  itself. Episodes say which series they are of.

## Verified

Blitfin on macOS against the local 12.4.0 server, typed by the script:

| Typed | Result |
|---|---|
| `/` `long` | one result, the long clip |
| `/` `spike` | all eight movies, series and episodes |
| `/` `zzz` | nothing, said as "nothing is called that" |
| `/` `lon`, enter | the long clip plays |
| `/` `show`, enter | the first result, an episode, plays by itself |
| `/` `wf` | `wf` is searched for; nothing gets marked |
| `/` `wf`, backspace three times | back at home |

## Not done, not verified

- No test drives this; only the runs above. The pause before asking was not timed.
- Results are shown as posters whatever they are, so an episode's wide still is cropped and
  looks soft.
- Only names are searched, and only movies, series and episodes: no people, no collections.
- An answer that arrives for an earlier wording is dropped only by being replaced; with a slow
  server it can show for a moment.
- The first hundred results by name and then the rest, like any level; no ranking.
- Not run on Linux.

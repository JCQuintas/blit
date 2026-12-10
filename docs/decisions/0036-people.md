# 0036: People on a page, and what somebody is in

Status: accepted (2026-12-10). The "cast/crew; people pages" of plan §6.2. Until now a page
named its people in lines of text (ADR 0031).

## Decision

- **A page about an item has a card for each of its people**, under "Cast and crew", between
  the item and "More like this": their picture where the server has one, their name, and
  under it the part ("as The Set", "Director", "Writer"). The first twelve, each once, by
  the first part the server lists them with. The lines of names above stay, and have
  everybody.
- **Somebody's card opens what they had a part in**: a grid of its own, named after them in
  the line at the top, of the movies and series anywhere on the server. Its cards open, play,
  are marked and have pages like any others; back returns to the page, on that person's
  card.
- **The server finds them**: `personIds` on `GetItems`, with the id the server gives for each
  person of an item (`BaseItemPerson.Id`; both checked in the specification of 12.4.0). A
  person is asked about by id, not by name, so two of one name stay two.
- **A person is a card like any other** (`ItemKind::Person`), so the ways to move, the
  pointer and a controller reach it with nothing new: accept or a click opens. The keys for
  watched and favourite do nothing on it, and it has no page of its own.

## Why not

- A page of its own for a person, with what the server says about them (it keeps a
  biography and a place and day of birth): the test server knows nothing about its people,
  so there was nothing to lay out or to try it on.
- Asking for episodes as well: where somebody is in a series the series is found, which is
  what somebody looks for. An episode with a guest in it is left out (see below).

## Verification

2026-12-10, macOS, against the test server (12.4.0), whose movies and show name four people
(`spikes/fixtures/make-media.sh`).

| Check | Result |
|---|---|
| tests of the client against recorded answers | people come with their ids; a listing names `personIds` when asked by person and not otherwise |
| live test: what the first person of the 4K movie is in, by name | the 4K movie, the 1080p movie, the show |
| unit test of a page's cards | the item, each person once with name and part, nobody without an id, what is alike |
| in a window, by controller: Movies, `north` on the first | the page: "Cast and crew" with three cards, "as The Set", "as The Edge", "Director" |
| then `down`, `right` | on the second of them; the line reads "A open  Menu more  B back" |
| `down`, `accept` | "Home › Movies › Spike 4K HDR10 (2026) › Ada Example", 3 items |
| then `back` | the page again, on her card |

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **No picture of a person was seen.** The test server has none, so the cards were grey; the
  mapping of a picture's tag and blur is not exercised by any answer on record.
- Movies and series only: an episode somebody was a guest in is not listed.
- Nothing of what the server says about a person: no biography, no dates.
- On the page of an episode the people's cards are wide, like the episode's, and a portrait
  would be cut to fit.
- More than twelve people have no cards, only their names in the lines.
- What somebody is in comes by name; it cannot be put in another order or narrowed down.
- Not run on Linux. No click on a card was made, only presses.

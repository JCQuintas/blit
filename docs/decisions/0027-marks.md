# 0027: Watched and favourite

Status: accepted (2026-12-04). "Watched/unwatched, favorite toggles with optimistic UI" from
plan §6.2.

## Decision

- **The client can set both marks** (`Jellyfin::set_played`, `set_favorite`: `POST` and `DELETE`
  on `/UserPlayedItems/{itemId}` and `/UserFavoriteItems/{itemId}`), and gets back what the
  server then has for the item.
- **In the grid, `w` toggles watched and `f` favourite on the selected card.** A card shows a
  check for watched (ADR 0023) and now a heart for a favourite. Any card takes them, a folder
  too; a series marked watched has its episodes marked by the server.
- **A mark shows at once.** The card changes before the server answers
  (`marked` in `crates/blitfin/src/browse.rs`: watched, or that taken back, also forgets where
  the user was in the item). The server's answer then replaces the guess; if it refuses, the
  marks before come back and the level says what went wrong.
- **Marks are sent one at a time.** They wait in a queue and the next goes when the server has
  answered. While more is on its way for an item, the server's answer for it is not shown,
  being older than what the user sees.

## Why one at a time

Pressing `w` and `f` in quick succession sent two requests at once, and one of the two changes
was lost, on the server itself: asked afterwards, it had only one of them. Each of the two
requests seems to read the item's marks, change its own, and write all of them back. This was
seen on 12.4.0, four times out of four with both keys pressed in the same instant.

## Verified

- A live test sets and clears both marks on an episode, reads them back through a listing each
  time, and gets "not found" for an item that does not exist.
- Blitfin on macOS, `w f` pressed in the same instant on a movie, five rounds: each round both
  marks flip, the scripted verdict and the server agree every time, and the card shows the
  check and the heart.
- Test: what a mark looks like before the server answers.

## Not done, not verified

- The refusal path (marks put back, the level saying why) was not exercised.
- No GPUI test drives this; the queue is only covered by the real runs above.
- Only in the grid: the player has no way to mark what plays.
- A mark made on one level is not carried to the levels above it until they are asked again,
  which going back does.
- No number of unwatched episodes on a series or season.

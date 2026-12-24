# 0066: What the critique found

Status: accepted (2026-12-24). After the four changes that ADR 0062 began, somebody who had
made none of them looked at thirteen pictures of the screens and at their source, by
Impeccable's rubric (ten heuristics, four points each): 31 of 40, "good", one finding that
stops somebody, eleven that slow them, three of polish. This is what was done about them.

## Decision

- **A language is called by its name.** The lists of audio and subtitles said "eng", "por",
  "fra", "deu", as files do. `app::tracks::language` knows the three letters (both forms)
  and the two of 43 languages, in English; one it does not know stays as the file has it.
  What is kept for a series still goes by the letters.
- **The player's line of keys** says "play" while nothing moves, has the way out third and
  not last, names `shift-q` for the options as a controller's line did, and goes on to a
  second line where the window is too narrow for one: its end was cut there, and its end
  was the way out. It stands on the ground of the controls (`OVER`), as the bar itself now
  does: the theme said so already, and the quiet words on the thinner ground came to 4.49
  to one over a white picture.
- **Cards fill their row.** As many as fit at their shape's width, as before, and then each
  as much wider as leaves the row's end as far from the right edge as its beginning is from
  the left (`Shape::wider`): five posters in 960 points left 114 empty on the right against
  24 on the left. On home and under a page too. A page's own card stays as big as its shape,
  and keeps no room for a name it does not show. Pictures are asked for by quarters of that
  widening, so a window dragged wider does not ask for every width.
- **The card the keys are on** has a ring of three points, which grows with the size, not
  of two pixels. What is left of something half watched is white on the card, as on the
  seek bar: in the accent it ran into the ring.
- **The mark on a card that leads to its page is an "i"**, not the three dots that open the
  list of more: the key for it is `i` and its word is "about".
- **The list of more says how each choice stands**: "Genre: any", "Order: by name". In a
  window too narrow for the choices along the top it is the only place for them. The line
  between its parts is not drawn against the row the keys are on.
- **A quality says what it is**: "Original quality", "Up to 8 Mbps". The list is of other
  things too, and had no word for these.
- **An address may be typed without its beginning.** "192.168.1.10:8096" is asked at as
  `http://`, "media.example.org" as `https://`: a name on the internet and the ports 443
  and 8920 get the safe one, a number, a name of the house and any other port the one a
  server at home answers to. What is asked at is put into the field. Nothing is tried
  twice, and a password is not sent to a name on the internet in the clear unasked.
- **The form says its keys**: "enter" on "Sign in", "shift enter" beside the line for a
  code, which nothing said and tab does not reach.
- **Blit's list** has a sign for a folder and one for a file, and names in the colour of
  text: all in the accent, with a stroke after each, they said nothing. Its rows, the
  arrow up and the line of keys begin at one edge. A folder that cannot be read says so in
  words ("This folder may not be opened.").
- **Smaller things.** The bar of a list is three to one against the ground (it was 1.8),
  the part of the seek bar not yet played 3.8 (2.25). The names over home's shelves are no
  smaller and no quieter than the names under the cards. A search that found nothing says
  what a search looks for.

## Checked

- Tests: language names, the player's line while paused and where its way out stands, the
  row that ends at the right edge at four widths, an address in thirteen spellings, a
  folder that is not there in words. `cargo test`: 315 pass.
- Pictures on macOS of every screen changed: home, a library, the list of more, a page, a
  search with nothing, the form, the player paused and with each of its lists, Blit's list.
- The caret, which the pictures handed over showed in no field: it was the dark half of its
  blink. Two runs of different length, one with it and one without.

## Left

- **Not done, for the owner to decide**: on a television everything starts at the first
  size, which is small from a couch, and the way to change it is quiet in a corner. The
  critique would start bigger when the first press comes from a controller. That changes
  what ADR 0058 decided.
- The name under the card the keys are on is no bolder: one weight of the font is built in.
- "about" is `i` in a grid and `alt-enter` in a search, where `i` is a letter.
- The list of more has eleven rows and the player's line nine pairs: more than is taken in
  at a glance.
- Nobody looked at the stretched cards in a very wide window, or at a size above the first.
- The names of languages are English, as everything is.

---
name: Blit and Blitfin
description: A streaming platform for your own server, and the player under it, drawn for a television and a desk alike.
colors:
  ground: "#0b0b0d"
  shelf: "#121215"
  surface: "#18191d"
  raised: "#23242a"
  lit: "#2e3038"
  pressed: "#3a3c45"
  line: "#26272c"
  line-strong: "#74767c"
  text: "#f4f5f6"
  text-soft: "#c9ccd1"
  text-quiet: "#9a9ea6"
  volt: "#c6ff3a"
  volt-wash: "#c6ff3a24"
  ink: "#0b0b0d"
  white: "#ffffff"
  white-over: "#e4e5e7"
  white-pressed: "#cbccd0"
  selected: "#c6ff3a59"
  mark-1: "#d6ff62"
  mark-2: "#c6ff3a"
  mark-3: "#b3ec2a"
  mark-4: "#9ed61f"
  mark-5: "#88c014"
  wrong: "#ff5a52"
  wrong-over: "#e8514a"
  wrong-pressed: "#cf4842"
  heart: "#ff4d6d"
  over: "#121215f7"
  over-thin: "#121215d9"
  scrim-player: "#000000e0"
  veil: "#0000009e"
  on-picture: "#ffffff29"
  on-picture-hover: "#ffffff42"
  on-picture-pressed: "#ffffff57"
  row-lit: "#ffffff1a"
  row-pressed: "#ffffff2b"
  bar: "#ffffff59"
  bar-lit: "#ffffff8c"
  track: "#ffffff4d"
  shade: "#00000099"
  shadow: "#0000008c"
typography:
  wordmark:
    fontFamily: "Archivo Wordmark"
    fontSize: "20px"
    fontWeight: 800
    lineHeight: 1
  display:
    fontFamily: "Archivo Titles"
    fontSize: "56px"
    fontWeight: 800
    lineHeight: 0.95
  headline:
    fontFamily: "Archivo"
    fontSize: "20px"
    fontWeight: 700
  title:
    fontFamily: "Archivo"
    fontSize: "18px"
    fontWeight: 700
  body:
    fontFamily: "Archivo"
    fontSize: "16px"
    fontWeight: 400
  label:
    fontFamily: "Archivo"
    fontSize: "14px"
    fontWeight: 600
  small:
    fontFamily: "Archivo"
    fontSize: "13px"
    fontWeight: 400
  caption:
    fontFamily: "Archivo"
    fontSize: "12px"
    fontWeight: 700
rounded:
  step: "2px"
  badge: "4px"
  cap: "5px"
  control: "8px"
  plate: "12px"
  panel: "14px"
  full: "9999px"
spacing:
  gap: "12px"
  rows-apart: "28px"
  player-edge: "24px"
  edge: "48px"
  bar: "64px"
components:
  button-white:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    height: "44px"
    padding: "0 20px"
  button-white-hover:
    backgroundColor: "{colors.white-over}"
  button-white-active:
    backgroundColor: "{colors.white-pressed}"
  button-glass:
    backgroundColor: "{colors.on-picture}"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    height: "44px"
    padding: "0 20px"
  button-glass-hover:
    backgroundColor: "{colors.on-picture-hover}"
  button-glass-active:
    backgroundColor: "{colors.on-picture-pressed}"
  button-plain:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    height: "44px"
    padding: "0 20px"
  button-plain-hover:
    backgroundColor: "{colors.lit}"
  button-plain-active:
    backgroundColor: "{colors.pressed}"
  button-wrong:
    backgroundColor: "{colors.wrong}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    height: "44px"
    padding: "0 20px"
  button-wrong-hover:
    backgroundColor: "{colors.wrong-over}"
  button-wrong-active:
    backgroundColor: "{colors.wrong-pressed}"
  button-round:
    backgroundColor: "{colors.on-picture}"
    textColor: "{colors.text}"
    rounded: "{rounded.full}"
    size: "44px"
  sign:
    textColor: "{colors.text}"
    rounded: "{rounded.full}"
    size: "40px"
  sign-hover:
    backgroundColor: "{colors.on-picture-hover}"
  sign-active:
    backgroundColor: "{colors.on-picture-pressed}"
  row:
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    height: "44px"
    padding: "6px 12px"
  row-hover:
    backgroundColor: "{colors.row-lit}"
  row-active:
    backgroundColor: "{colors.row-pressed}"
  chip:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    height: "36px"
    padding: "0 14px"
  chip-hover:
    backgroundColor: "{colors.lit}"
  chip-active:
    backgroundColor: "{colors.pressed}"
  chip-on:
    backgroundColor: "{colors.volt-wash}"
    textColor: "{colors.volt}"
  badge:
    textColor: "{colors.text-soft}"
    typography: "{typography.caption}"
    rounded: "{rounded.badge}"
    padding: "0 6px"
  panel:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.panel}"
    padding: "8px"
  list:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    rounded: "{rounded.panel}"
    width: "340px"
    padding: "8px"
  switch:
    backgroundColor: "{colors.line-strong}"
    rounded: "{rounded.full}"
    width: "40px"
    height: "24px"
    padding: "3px"
  switch-on:
    backgroundColor: "{colors.volt}"
  field:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    height: "46px"
  card-picture:
    backgroundColor: "{colors.raised}"
    rounded: "{rounded.control}"
  legend:
    backgroundColor: "{colors.over}"
    textColor: "{colors.text-soft}"
    typography: "{typography.small}"
    rounded: "{rounded.plate}"
    padding: "8px 16px"
  key-cap:
    textColor: "{colors.text}"
    typography: "{typography.caption}"
    rounded: "{rounded.cap}"
    height: "22px"
    padding: "0 5px"
  pad-cap:
    backgroundColor: "{colors.text}"
    textColor: "{colors.ink}"
    typography: "{typography.caption}"
    rounded: "{rounded.full}"
    height: "22px"
    padding: "0 5px"
  seen:
    backgroundColor: "{colors.volt}"
    textColor: "{colors.ink}"
    rounded: "{rounded.full}"
    size: "22px"
---

# Design System: Blit and Blitfin

## Overview

The names in this file (the North Star, the colours, the rules) are proposed, not confirmed: the owner may rename them.

**Creative North Star: "The Ten-Foot Marquee"**

Blitfin is a streaming platform for a server of one's own, played straight. Artwork fills the window and the program is a thin shell over it. It is read from a couch, ten feet away, and from a desk. The owner asked for a look "like if we are scrolling a netflix or similar web platform", "A finished product", "Made for the TV". Blit, the player, is the same shell with nothing but a file in it.

The ground is nearly black and takes a little of the colour of the picture in front. Two things carry across a room: white, for where the selection is and for the one button a screen is about, and one brand colour, a yellow green, for the mark, for progress, and for what is on. Names of films are set as a poster sets them, in capitals, in a narrow heavy cut. The block is the unit of the brand: both marks are made of blocks, and so are faces without a picture, steps to pick from, the sign under where the user is, and what waits.

What was refused: the look of a developer's tool, text rows on a flat ground with no identity. The owner's words for it were "No identity, Flat and empty, Bare text rows, Parts don't match". Also refused: hints about keys standing on a screen unasked, and custom dialogs where the system has its own.

This file records what the programs draw today. They are drawn by GPUI, not by a browser: `crates/app/src/theme.rs` holds every colour, `crates/app/src/parts.rs` the shared parts. Lengths are points passed to `size::sized`. They are written here as pixels at the first size step and grow with the size picked: six steps, 1, 1.25, 1.5, 2, 2.5 and 3 times, never bigger than the window has room for (docs/decisions/0058).

**Key Characteristics:**

- Artwork across the window, the shell thin over it.
- A ground that is nearly black, tinted by the picture in front.
- White means "here" and "go". Volt means "ours", "this far" and "on".
- Poster type for names. One family, Archivo, for everything.
- Blocks as the unit of the brand.
- Every screen works by controller, keys and pointer.
- Nothing says what to press unless asked, or unless a controller is in use.

## Colors

Near-black neutrals in six steps, one loud yellow green used sparingly, and pure white for focus. Nothing else has a colour but what went wrong and a favourite's heart.

### Primary

- **Volt Lime** (`volt`): the mark, how far something was played, what is on (a switch, a tick, a filter that narrows, the group's sign), a rating's star, the caret in a field, the three blocks under where the user is in the bar, a folder's sign in Blit's list.
- **Volt Wash** (`volt-wash`): behind a chip that is on, with Volt Lime words on it.
- **Selection Wash** (`selected`): behind selected text in a field.
- **Mark Columns** (`mark-1` to `mark-5`): the five columns of both marks, light to dark, left to right. Only the mark uses them.

### Secondary

- **Focus White** (`white`): the ring around what is selected, the one button a screen is about, the knob of a bar, the volume's filled part, the key that is lit on the board of keys, the edge of a field that has the keys.
- **Focus White, over and pressed** (`white-over`, `white-pressed`): that button under the pointer and held.
- **Ink** (`ink`): what stands on white or on Volt Lime. The same value as the ground.

### Tertiary

- **Wrong Red** (`wrong`): a message that something went wrong, the edge of a field that is missing something, a row or button that takes something away for good (sign out). `wrong-over` and `wrong-pressed` are that button under the pointer and held.
- **Heart Pink** (`heart`): a favourite's heart, and nothing else.

### Neutral

- **Cinema Black** (`ground`): what everything stands on.
- **Shelf Black** (`shelf`): a band across the window: the side that holds the form to sign in, the board of keys, behind a picture that has not come, the drop frame in Blit while a file is held over it.
- **Panel Charcoal** (`surface`): a panel: a menu, a list to pick from, a dialog, a tip.
- **Raised Slate** (`raised`): where a picture is to come, what is typed into, a button that only stands by, a chip, a key.
- **Lit Slate** and **Pressed Slate** (`lit`, `pressed`): the same under the pointer, and held. Pressed Slate is also a step that is not lit. A switch that is off is not Lit Slate: on the row the selection is on it would not show.
- **Hairline** (`line`): a line between things and around a panel.
- **Strong Line** (`line-strong`): a line that is all there is to find a thing by: the edge of a field, of a key's cap, of a badge, of a card under the pointer. Four to one against the ground.
- **Screen White** (`text`): what is read.
- **Soft Grey** (`text-soft`): what is read beside it: a description, a name the selection is not on.
- **Quiet Grey** (`text-quiet`): a label, a count, a hint. Seven to one against the ground.

### Over a picture

- **Glass** (`on-picture`, `on-picture-hover`, `on-picture-pressed`): a button on a picture, and a round sign under the pointer and held.
- **Row Lit** and **Row Pressed** (`row-lit`, `row-pressed`): the row the selection or the pointer is on, and held.
- **Over** and **Over Thin** (`over`, `over-thin`): a panel over a picture that has to be read (the legend, what a key just did), and one that only says something (the plate behind the waiting mark).
- **Player Scrim** (`scrim-player`): black at 88%, fading to nothing, behind the player's heading and controls.
- **Veil** (`veil`): what dims a screen behind a question.
- **Shade** (`shade`): behind a small sign on a card's picture, to tell it from the picture.
- **Bar** and **Bar Lit** (`bar`, `bar-lit`): the scrollbar's grip, and under the pointer or held.
- **Track** (`track`): the part of a bar not yet played.
- **Shadow** (`shadow`): what a panel casts.

### Named Rules

**The White Is Here Rule.** Where the selection is, is white. The one button a screen is about is white. Volt Lime is never where the selection is.

**The One Colour Rule.** Volt Lime is the only brand colour. It marks the mark, progress, what is on. Nothing is Volt Lime for decoration.

**The Borrowed Ground Rule.** Under a picture that goes across the window (home's top, an item's page), the ground, the bar and the scrims are the ground with 14% of the picture's average colour mixed in (`theme::tinted`). The colour comes from the blur the server sends with a picture, so it is known before the picture is. Everywhere else the ground is plain.

**The Named Colour Rule.** A screen writes no colour literal. Every colour has a name in `theme.rs`. The one exception is a face made from a name, whose hue comes from the name itself.

## Typography

**Display Font:** Archivo ExtraCondensed, ExtraBold (`theme::FONT_NARROW`, asked for as "Archivo Titles"). Names in capitals, as a poster sets them.
**Body Font:** Archivo (`theme::FONT`) in Regular, SemiBold and Bold.
**Brand Font:** Archivo SemiExpanded, ExtraBold (`theme::FONT_WIDE`, asked for as "Archivo Wordmark"). Only the programs' own names.

The font files are in `crates/app/fonts/` and are built into the programs, so a name looks the same on every system. The two cuts' files carry a family name of their own, which `name_cuts.py` there gives them: by the names Archivo comes with, Windows does not find them. What Archivo has no letter for is drawn by the system's font, and on a page in a browser by IBM Plex Sans, which is brought along for that.

### Hierarchy

- **Wordmark** (SemiExpanded 800, 20px in the bar, line height 1): "blit", and "fin" after it in Volt Lime. 22px at the top of Blit's list, 28px on the wall beside the form. The mark beside it is 1.18 times as high.
- **Display** (ExtraCondensed 800, 56px, line height 0.95, capitals): the name at home's top and on an item's page, two lines at most. Smaller where there is less room: 52px on the wall beside the form, 46px on Blit's start, 44px for a folder's name in Blit, 40px for a library's name and for home's top in a low window. Always through `parts::title`, which puts it in capitals.
- **Headline** (Bold, 20px): a question in a dialog. 22px for the heading of the form to sign in.
- **Title** (Bold, 18px): the name over a row of cards, what plays in the player's heading. SemiBold at 18px for the line under a page's name. Regular at 18px in the search's field.
- **Body** (Regular, 16px): descriptions, rows of a list, buttons (Bold). No size is set at a window's root, so this is the framework's own.
- **Label** (SemiBold, 14px): a card's name, the line of facts under a name, a chip. 15px for the names in the bar: Medium, and SemiBold for where the user is.
- **Small** (Regular, 13px): the line under a card's name, the legend, a message under a field, the status of the form. SemiBold for a field's label, a time on the seek bar, a crumb.
- **Caption** (Bold, 12px): the name over a group of rows, a badge, a key's cap, a label at a page's foot.

### Named Rules

**The Poster Rule.** A name that is a title is set by `parts::title`: narrow, heavy, in capitals. Nothing else is set in capitals but the word in a badge as the server gives it.

**The One Family Rule.** Everything is Archivo. What is drawn outside a window's top view (a tip under the pointer) says its font itself, because it does not inherit it.

## Layout

Laid out for a window 960 by 540 points, which is how the programs open and what a television shows at twice the size. Nothing is laid out for a window smaller than 640 by 360 (520 high for the form and for a screen with the board of keys).

- **Edges.** Blitfin's screens and Blit's list begin 48px from the window's sides (`edge`), and 16px in a window under 640px wide (`size::edge`). The player's controls begin 24px in (`player-edge`).
- **The bar.** 64px high across the top (`bar`), 28px between its parts. The libraries' names are a line that goes along where they do not all fit. In a window under 640px wide it is along the bottom instead (docs/decisions/0087), 56px high on the ground with a Line over it: four places that share its width, Home, Libraries, Search and More, and the group's sign in Volt between the last two while in one. Each is a 22px sign over its name at 12px, Quiet Text, 44px high with 6px at either side; the one the user is at is white and bold with the three Volt blocks over it. "Libraries" brings the list of them, the one the user is in ticked. A list there comes up from the bar, 12px from the window's sides, with the Veil over everything behind it (docs/decisions/0088).
- **Cards.** Three shapes: a poster 108 by 162, a wide picture 240 by 135, a round face 112 across. 12px between cards (`gap`). A row that goes sideways draws posters a third bigger. In a window under 640px wide a row shows two wide pictures and a third of the next, or three posters and a third, and a grid three posters across. Wide pictures in a grid there, and a season's episodes on its page, are a list downward (docs/decisions/0089): a row to each, the picture 128px wide at the left, 12px, then the name (15px, semibold), a quiet line of 13px (how long, then what a card says under its name) and two lines of 13px of what it is about; 12px between rows. Words held to a number of lines end in "…". Cards are widened so that a row ends as far from the right edge as it begins from the left. Under a picture, 6px, then room for two lines of 20px.
- **Rows of cards.** A name 40px high, then the cards. 28px from one row's cards to the next row's name (`rows-apart`).
- **Home's top.** The window's height less 250px, between 180 and 420px. A window lower than 440px has no top: the rows begin under the bar.
- **Spacing rhythm.** Gaps and paddings seen: 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 24, 28, 48. 8 and 12 inside a part, 10 and 14 between parts of a group, 48 at the edges.
- **Hit sizes.** A button and a row are 44px high. A sign in a bar is 40px across, in the player 44px (52px for pause). A chip is 36px high. Where a finger is the pointer (docs/decisions/0088) no sign is under 44px to hit, drawn as big as it was (`parts::sign_room`), the seek line is 44px high to hit and drawn as it was along the middle of that, and the player's buttons are 8px apart.
- **Narrow windows.** Under 640px wide (a phone held upright, docs/decisions/0086), Blitfin's bar is along the bottom (above), an item's page has a top three fifths of the window high with no scrim at its left, and its way back as a round sign over its picture's top left, which once the page was drawn up stands in a band of the ground's colour with the page's name (Display 18px, a Line under the band); a library's head has its two choices as signs at its end (Volt Wash behind the filter's while it narrows) and what is said of the library under its name in 13px; the button a top is about is as wide as the words over it, and Settings has the line of subtitles over its rows, not beside them, and its sections' names as a bar along the bottom like Blitfin's, a sign over each (play, subtitles, options); where nothing is selected, under a finger, every row says under its name what it does. Where a finger is the pointer a row has no signs for going along it. The six sizes go from once to the window's width over 300px there, and to no more than one and a half times (docs/decisions/0089). Under 760px wide the form to sign in has no wall beside it. Under 560px wide the player leaves parts of its controls out.

## Elevation & Depth

Depth is by tone, not by shadow. The ground, a shelf, a panel and what is raised are four steps of the same near-black, each a little lighter. Over a picture, depth is by scrim: the picture is darkened towards the edge where words are.

### Shadow Vocabulary

- **Panel** (`0 20px 48px` in Shadow, `#0000008c`): under a panel that floats over a screen: a menu, a dialog, the card that says what plays next. The only shadow written in the code. It does not grow with the size picked.
- **Knob** (the framework's medium shadow, `shadow_md`): under the knob of the seek bar and of the volume.

### Scrims

A scrim is a gradient of two stops: a colour at one edge, the same colour with nothing of it left at the other (`parts::scrim`). GPUI draws no more than two stops.

- **Home's top:** the tinted ground at 20% all over, at 94% from the left across 70% of the width, and at full from the bottom across half the height, so the picture ends in the ground.
- **An item's page:** the same, 30% all over, 85% of the width from the left, 60% of the height from the bottom.
- **The bar over a picture:** the tinted ground at 86% at the top, fading down. Over what scrolled under it, and in a library, the bar is solid with a Hairline under it.
- **The player:** Player Scrim from the top behind the heading and from the bottom behind the controls.

### Named Rules

**The Solid Panel Rule.** Nothing is blurred behind a panel: GPUI cannot. A panel is solid Panel Charcoal, or Over at 97% where it lies on a playing picture.

**The One Ring Rule.** One thing looks selected. The ring is where the keys are. It is not around a card while a list or a question is open over it, and what opened a list is lit, not ringed.

## Shapes

Corners are gently rounded and consistent by kind.

- **Controls (8px):** buttons, rows, pictures of cards, fields, keys of the board, the names in the bar.
- **Panels (14px):** menus, dialogs, Blit's drop frame. **Plates (12px):** the legend, a message over the player. The plate behind the waiting mark is 18px.
- **Small things:** a badge 4px, a key's cap 5px, a step's block 2px.
- **Full round:** chips, switches, round buttons and signs, a controller's button cap, the marks on a card (seen, heart, the way to its page), bars and their knobs, a person's picture.
- **Blocks:** a block of the mark has corners of 17% of its side. A face made from a name has corners of 22% of its size, or is round among other people.
- **The ring:** a white line 3px thick, 3px away from what it is around, its corner the thing's own plus 6px. It is drawn as a child of the thing, not as an outline.
- **Lines:** one pixel, Hairline, between groups of rows, around a panel, under a solid bar. One pixel is the one length that does not grow with the size picked.
- **Under a finger:** nothing (docs/decisions/0087). No white line, no lit row, and what a finger passes while it draws a screen along takes no selection: home's top stays about its first card. A key or a controller's button brings the selection back, and a touch takes it away again; a phone's own way back is no such key. In the player a touch on the picture brings the controls and puts them away, and does not pause (docs/decisions/0088).
- **Under the pointer:** the selection (docs/decisions/0074). The pointer coming over a card or a row puts the selection there, so one thing is lit and the keys go on from it; nothing is brought into view for that. Only a card that cannot have the ring, under a list or while a search has the keys, gets a 2px Strong Line edge instead, white while pressed.

## Components

### The mark and the wordmark

Both marks are five columns of square blocks in the five Mark Columns colours. Blit's is a triangle that points on, Blitfin's a fin. The wordmark is the mark and the name beside it in the wide cut. While something is waited for, the mark's columns light one after another (`parts::waiting`): each from 22% to full and back, 1.1 seconds a round, each column a little after the one before.

### Buttons

One shape: 44px high, 20px to the sides, 8px corners, 8px between sign and words, words in Bold. Four fills.

- **White:** the one button a screen is about: play, resume, sign in, open, skip. Ink on white. Under the pointer `white-over`, held `white-pressed`.
- **Glass:** beside it, on a picture: "More info", "From the start". White at 16%, 26% under the pointer, 34% held.
- **Plain:** beside it, on the ground or a panel: "Cancel", "Try again", "Sign in with a code". Raised Slate, then Lit, then Pressed.
- **Wrong:** what cannot be taken back: the answer that signs out. Ink on Wrong Red. Under the pointer `wrong-over`, held `wrong-pressed`.
- **Round:** a button for a sign alone, 44px across: favourite, watched, on an item's page. The sign takes Heart Pink or Volt Lime while it is on.
- **Small:** in the card that says what plays next, buttons are 36px high with 14px words.

Every button has the pointing cursor and answers the pointer: one fill under it, another while held (docs/decisions/0065). The selected one has the ring.

### Signs

A sign is an `app::Icon`: a drawing in `crates/app/icons/`, 24 by 24, drawn in the colour it is given. Most are lines 2 wide with round ends, a few are filled (play). A sign to click (`parts::sign`) is a circle with no fill until the pointer is on it (Glass hover, Glass pressed), the drawing half its size. In the player the sign whose list is open keeps a Glass fill, and the one the keys are on has the ring (docs/decisions/0081).

### Cards

A picture with 8px corners on Raised Slate, and under it the name (SemiBold 14px, Soft Grey, Screen White while selected) and one quiet line (13px). A name alone may take both lines.

- While the picture is on its way, the server's blur of it shows. With no picture at all, a quiet sign of the kind (film, folder), or the face the person's name makes.
- On the picture: a heart at the top left on a Shade circle, the seen mark at the top right (a 22px Volt Lime circle with an Ink tick), progress along the bottom 8px in (a 4px bar, Volt Lime on Track).
- A card that plays at once has a 28px round sign at its bottom right that leads to its page, shown on the selected card and under the pointer.
- Selected: the ring. Under the pointer: a 2px Strong Line edge. Pressed: that edge in white.

### The bar

The wordmark at the left (to home), then "Home" and the libraries, then at the right the group's sign where there is one, the search, and the face of who is signed in. A name is 15px with 8px corners behind it under the pointer. Where the user is has three 4px Volt Lime blocks under it and is SemiBold. The keys get onto the bar by `up` from the first row (docs/decisions/0081): the name or the sign they are on has the ring, and no card has it meanwhile.

### Chips

36px high, fully round, SemiBold 14px, a 16px sign before the words: "Filter" and "Sort" in a library, "Up" in Blit's list, a server found on the network. Raised Slate, Lit under the pointer, Pressed held. On (it narrows): Volt Wash with Volt Lime words and sign, and no change under the pointer. The chip whose list is open is Lit.

### Badges

A word in a thin Strong Line frame (4px corners, Bold 12px, Soft Grey) beside a name: how it is rated, that it is 4K or HDR.

### Panels, rows and what stands in them

- **Panel:** Panel Charcoal, a Hairline around it, 14px corners, 8px inside, the Panel shadow. A question is a panel 420px wide with 24px inside, in the middle of the window over the Veil, its answers side by side at the right.
- **The player's list:** a Panel 340px wide over the controls' right end, 16px from the window's edge, its lower edge on the controls' upper one, as high as its rows and no higher than the window has room for: the rows scroll under its name (Bold 16px). Nothing else on the screen moves for it. A list of tracks has the tracks and nothing else; what there is to set about what plays is all in the options. A list got to from another has the way back before its name, a 32px sign. A row there is SemiBold 15px, with what tells it from another of its name Regular 13px in Quiet Grey under it ("English", "5.1 · Dolby Digital"). In a window too low for 200px of it over the controls it covers them.
- **Row:** 44px high at least, 12px to the sides, 8px corners, 12px between its parts. Row Lit where the selection or the pointer is, Row Pressed held. A row that takes something away has its words in Wrong Red.
- **Row's end:** pushed to the right, Quiet Grey: what is set, a Volt Lime tick for what is picked, a switch, a way-on sign, a key's cap. The list under the face has no switch and no steps: what is set is set in Settings.
- **Group name:** Bold 12px, Quiet Grey, over a group of rows. The player's lists have none: what was a group there is a list of its own, a row away.
- **Rule:** a Hairline with 12px to its sides between groups.
- **Switch:** 40 by 24px, fully round, an 18px knob. Off: Strong Line grey with a white knob at the left, which shows on a row whether it is lit or not. On: Volt Lime with an Ink knob at the right.
- **Steps:** blocks of 10px with 2px corners, 3px apart, Volt Lime up to the one picked and Pressed Slate after it: the six sizes.

### Fields

What is typed is typed into `app::field::TextField`, which has the caret, the selection, the clipboard and the pointer of a place to type. A field on the form is 46px high on Raised Slate with 8px corners and a SemiBold 13px label over it. Its edge is 1px Strong Line, 2px white while it has the keys, 1px Wrong Red while something is missing, with the reason under it in Wrong Red at 13px. The search's field is 52px high with 18px text, a quiet search sign before it and a sign that empties it after. The caret is Volt Lime and blinks every 530ms. Selected text has Selection Wash behind it. What stands in an empty field is Quiet Grey.

### The seek bar

A line 5px high and fully round: Track for what is left, Volt Lime for what was played, a 16px white knob with the Knob shadow. A time at each end (SemiBold 13px, Soft Grey). Under the pointer, the time there on a Player Scrim plate, and where the server has them a small picture 160px wide in a 2px white frame. The volume is the same line, 80px wide, filled in white: not in the apps for Android and iOS, where the device has keys for it.

### The legend and caps

The line that says what to press (`legend::line`): a plate in Over with a Hairline, 12px corners, 13px words in Soft Grey, 18px between pairs. A key is a cap in a Strong Line frame (22px high, 5px corners, Bold 12px). A controller's button is a round cap, Ink on Screen White, and on a white button Screen White on Ink. The line is there for somebody at a controller, and for somebody at the keys only after `?`. Where there are no keys, in the apps for a phone and a television and in a phone's browser, nothing offers them: no "Keyboard shortcuts" in a list, no cap after a button's name (docs/decisions/0085).

### Faces

Somebody the server has no picture of gets a face of five blocks by five, mirrored left to right, in a hue made from the name (`parts::face`). 36px in the bar. Round among other people on an item's page.

### The board of keys

A band in Shelf Black along the bottom, a Hairline over it. Keys are 48 by 40px (wide ones 100px), 8px corners, 4px apart, Raised Slate. The selected key is white with Ink.

### Blit's start

The mark at 104px, "Play a video" in Display at 46px, one soft line that says how, and one white button, "Open…", with the ring. In the upper right corner, 20px down and 24px in, a 40px sign for what there is to set (`Icon::Options`), a controller's start button as a cap before it while one is in use; the bar over the list of files has the same sign at its far end (docs/decisions/0077). While a file is held over the window, a dashed 2px Volt Lime frame with 14px corners shows 12px in, on Shelf Black, and the title turns Volt Lime.

### Settings

One screen for everything there is to set (docs/decisions/0073), both programs' (`app::settings`, docs/decisions/0077; Blit's has "Subtitles" and "General"), reached in Blitfin from the list under the face: the way back and "Settings" in Display at 40px, under them the sections by name as the bar has the libraries ("Playback", "Subtitles", "General"; `parts::place`, three Volt Lime blocks under the one that shows, the ring around it while the selection is on the names, and a controller's two upper buttons as caps after the last name while one is in use), then the rows of the section that shows, one column at most 640px wide. A row is 48px high, its name in SemiBold 16px, and how it is set at its end: a switch, the six steps, or the name of what is picked in Quiet Grey, White on the lit row. How every row is set ends at one line 32px in from the row's right edge. A row of several has a 14px arrow down in that 32px, on every such row and in one place whatever it is set to: picked, by a click or by `enter`, the row lists all it can be in a panel hung from the row's bottom edge, its right side 8px in from the row's, at least 200px wide, rows in Medium 15px, a Volt Lime tick at what is set and the selection on one of them; a press anywhere else puts it away. With a controller in use there is no list: the ways to turn the row, a 14px sign back and a sign on in 28px circles, stand either side of the name on the lit row only, each only where there is somewhere to go, as far apart as the row's longest name needs, the name in the middle, so neither moves as the name changes. Beside the rows, 400px wide, what the lit row does: its name in Bold 17px and a sentence or two in Quiet Grey 15px, and over them, in the subtitles' section, a line of subtitles in the look picked on a 16:9 picture of the user's own with 12px corners (the first that goes across of what home shows; until it is there, a plate that goes from Pressed Slate at its top to Shelf Black), as high above its bottom as the position picked puts it (docs/decisions/0076). Under 960px wide the column goes, and the sentence stands under the lit row's name in 13px. No row leads to a second screen, and nothing asks to be saved: a change holds at once.

### Subtitles

How subtitles look is the viewer's pick, not the brand's (docs/decisions/0069): a colour (white, yellow `#ffe64d`, cyan `#6be4ff`, green `#86f97a`), an edge (outline, shadow, none) in a colour of its own (black, grey `#606060`, white, red `#c81e1e`, blue `#1e46c8`; docs/decisions/0077) and a background (none, dim at half of black, black), how much of the letters there is (all, three quarters, half), their weight (regular, bold) and how high they stand (at the bottom, a tenth of the picture up, a fifth; docs/decisions/0076), and a size of their own in six steps. The player draws them, not the screens.

### Motion

Little moves. Home's top brings another card's picture and words in over 220ms, the picture over the one before it, so nothing goes dark between two cards. The waiting mark lights its columns in a 1.1 second round. The turning sign goes round once a second. The player's controls and the pointer go away after 3 seconds of rest. Nothing slides, scales or bounces.

## Do's and Don'ts

### Do:

- **Do** take every colour from `crates/app/src/theme.rs` by name. A screen writes no colour literal.
- **Do** write every length as `size::sized(points)`, and divide arithmetic on the window's size by `size::times` first. A line one pixel thin is the exception.
- **Do** build screens from `app::parts`: `button`, `round`, `sign`, `ringed`, `place`, `panel`, `row`, `row_end`, `group`, `rule`, `switch`, `chip`, `badge`, `progress`, `scrim`, `face`, `title`, `mark`, `wordmark`, `waiting`.
- **Do** use white for where the selection is and for the one button a screen is about, and only one white button to a screen.
- **Do** keep Volt Lime for the mark, progress, and what is on.
- **Do** set a title with `parts::title`: Archivo ExtraCondensed, ExtraBold, capitals.
- **Do** use `app::Icon` for a sign, in the colour it is given.
- **Do** give what can be clicked `cursor_pointer`, a `hover` and an `active` fill.
- **Do** make every screen, list and action reachable by controller, keys and pointer, and give whatever a key does something to click as well.
- **Do** darken a picture under words with a scrim of two stops, from the edge the words are at.
- **Do** put `app::scrollbar` beside what scrolls (12px wide, a grip in Bar, Bar Lit under the pointer; under a finger half as wide, and it takes no touch).
- **Do** use the system's own where it has one: its dialog for a file, its menu bar.
- **Do** type into `app::field::TextField`.

### Don't:

- **Don't** blur what is behind a panel. GPUI has no backdrop blur. Panels are solid.
- **Don't** design a gradient of more than two stops. GPUI draws two.
- **Don't** space letters. GPUI has no letter spacing: capitals stand as the font sets them.
- **Don't** turn or scale a box. GPUI transforms no boxes. Only a sign's drawing turns (the turning sign).
- **Don't** put Volt Lime where the selection is. The selection is white.
- **Don't** use a character where a sign is meant: no glyphs, no emoji. A sign is an `app::Icon`.
- **Don't** write a key's name on a button, or leave a hint about what to press on a screen unasked. The legend is for a controller in use, or after `?`.
- **Don't** say over a picture that it plays.
- **Don't** ring two things at once.
- **Don't** add a colour. Besides the neutrals, white and Volt Lime there are Wrong Red and Heart Pink, each with one job.
- **Don't** bring back the look that was refused: bare text rows on a flat ground, with no identity.
- **Don't** gather text from key presses on a screen, or draw a dialog of one's own for a file.

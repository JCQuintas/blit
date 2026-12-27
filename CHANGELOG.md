# blit

## 0.3.2

### Patch Changes

- 58afb01: On a phone held upright Blitfin's bar is along the bottom.
- 081b761: A browser's back goes back inside Blitfin instead of leaving the page.
- d4e858a: On a phone the player steps back and forward, and signs and the seek line are bigger to touch.
- d4e858a: On a phone going back selects nothing, the sign-in form is not faded, and subtitles stand clear of the seek line.
- d4e858a: On a phone an item's page shows its first row and Settings says what each row does.
- d4e858a: On a phone a touch on the picture brings the player's controls and no longer pauses.
- 081b761: On a phone a season's episodes and a playlist are lists downward that say what each is about.
- d4e858a: On a phone a library has Filter and Sort at its top.
- 58afb01: Nothing is selected while a finger scrolls or touches.
- b86216d: On a phone held upright Settings has its sections along the bottom.
- 081b761: "Size of everything" works on a phone held upright.
- 081b761: Signing in shows that it waits for the server, and asking for a code can be given up.

## 0.3.1

### Patch Changes

- 29ddfab: On a phone the player has a button that turns the screen sideways.
- c246ef6: On a phone the app's icon fills its place, with no white around it.
- 7b7c42a: The programs' icons are in the brand's colour.
- 29ddfab: "Keyboard shortcuts" is no longer offered on phones and televisions.
- f792c89: Blitfin's screens fit a phone held upright.
- 74e99e1: Signing in gives up after 15 seconds on a server that does not answer.
- 1829475: The iPhone app no longer stays blank when iOS stops its page.

## 0.3.0

### Minor Changes

- 3c4311b: Everything in Blitfin can be reached with the arrow keys alone, as a television's remote has them.
- bbdaa10: Blitfin for Android phones and televisions, as a package to install.
- 5cf5e8d: Blitfin for iPhone and iPad, as an unsigned file to install with a sideloading tool.

## 0.2.0

### Minor Changes

- 421ab8f: Blitfin: picking a film or a show opens its page; a card still plays at once in "Continue watching", "Next up", a season's episodes and playlists.
- 117a336: Blitfin: signing in and searching have real text fields (caret, selection, copy and paste, accents), and a password can be shown while it is typed.
- c449cf3: Settings: a row that is one of several lists them all, on a click or `enter`, to pick from.
- fb8b2e1: Blitfin: a search shows what it found in rows by kind (movies, shows, episodes), and its field has a cross that empties it.
- 697d65b: Blitfin: a series' page has one button that plays or resumes the next episode ("Resume S2:E4"), with its seasons in a row under it.
- 8f419fe: Blitfin is quicker: screens show at once what they showed last, what you rest on is fetched ahead, and what changes on the server shows without leaving the screen.
- 4864c6c: Subtitles can be given a look: colour, opacity, weight, edge and its colour, background and position. Subtitles that are pictures stay as they were made.
- 9dee340: The player has a speed (`[` and `]`), buttons to step back and forward, plays a file again from its end, and offers "Try again" when something goes wrong.
- fa0c1ef: Blitfin: a quality is picked by the size of its picture ("Original", "4K", "1080p", "720p", "480p"), not by bits a second.
- c449cf3: Blit has Settings (`cmd-,`, `ctrl-,` off macOS): how subtitles look, and how big everything is drawn.
- 5ec5508: Blitfin: one Settings screen (`cmd-,`, `ctrl-,` off macOS) for everything there is to set, with three new: "Play the next episode", "Jump back and forward" and "Clear what is kept".
- 512050c: A new look for both programs: a bar across the top, a home of rows that go sideways, a page for each item, menus as panels, and each program's own mark, colour and typeface.
- 7f9f396: Blitfin's page comes as a container image too: `podman run -p 8080:80 ghcr.io/jcquintas/blitfin` (or `docker`), then `http://localhost:8080/`.
- 721950e: The player's lists are panels over the controls. A track is named by its language, and everything to set ("Quality", "Speed", "Subtitle appearance") is in the options.
- 1c912a0: The player has a volume slider, remembers the volume, and hides the pointer with the controls.
- b0f8ab2: Blitfin: watch together with others on the same server (Jellyfin's SyncPlay). "Watch together" at the top right starts or joins a group, which plays, pauses and seeks as one.
- b71f879: Blitfin: an item's page has "About" at its foot: who made it, how fine its picture is, and its languages. Blit's list of files says how big each is.
- 2719e4f: Blit opens a file dropped on it or picked with "Open…", and stays on the last picture at the end. Keys are shown only on `?`, libraries have "Filter" and "Sort", and a Mac has a menu bar.
- 8e87db5: Blitfin: cards fill the width of the window, and a server's address can be typed without `http://`.
- d00c320: What scrolls has a bar to drag, buttons and cards show that they are pressed, and a mouse's button for going back goes back.

### Patch Changes

- a0d69e5: Fixed on a Mac: a click on the picture pauses, a double click goes to full screen, and the wheel turns the volume.
- 2799dae: Fixed in a browser: stutter while a subtitle showed over the controls, subtitles left under the controls, and a message over the screen written in black.
- 2a4cef6: Blit: a file held over the window shows where to drop it, and closing the window on a Mac no longer prints an error.
- a0f37e6: Blitfin: "Playlists" is hidden while there are none.
- 1e98671: The selection goes where the pointer is, so one thing is lit and not two.
- ff86924: Blitfin: on the page of a film or a show, the bar at the top marks the library it is in.
- 421dd38: Fixed on Windows: names and titles came out in the system's font.

## 0.1.0

### Minor Changes

- 93622bc: The first release. Blit plays a file, a folder or an address. Blitfin is a client for Jellyfin servers on the same player. Both are here for macOS (Apple silicon), for Linux as Flatpaks and for Windows as zips, and Blitfin also as a page of static files for any web server to hand out.
  
  Nothing is signed yet, so macOS and Windows ask before they start either. On Windows the controls are not drawn over the picture yet: the keys, the pointer and a controller do what they do elsewhere, unseen.

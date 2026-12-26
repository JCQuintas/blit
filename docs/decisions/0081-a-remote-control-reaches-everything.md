# 0081: A remote control reaches everything: four arrows, one button to accept, one to go back

Status: accepted (2026-12-26). Asked for after 0080 said what a television's remote could
not get to: "we need to fix the tv remote limits, it needs to work". Tried in a browser
without a window and, inside the app, on the SDK's pretend television, which has nothing
to touch. **On no real television.**

## What was wrong

A remote control has four arrows, a middle key and "back". Some have keys for what plays
(play, rewind, forward) and little else. With those:

- **Nothing could be typed.** On the form to sign in no keyboard came, so there was no
  way to say which server. GPUI's side for a browser asks for the system's keyboard only
  where a finger touched a field, and a television has no finger.
- **"Use a code from another device" could not be got to**, the way to sign in that asks
  for the least typing: it had `shift-enter`, a controller's button and a click.
- **The bar along the top could not be got to**: the libraries by name, the search, and
  the face, behind which are Settings, watching together, switching user and signing out.
- **A page's marks could not be set** (watched, favourite), nor could it be played from
  its start: `w`, `f` and `shift-enter`.
- **The player's lists could not be opened** (subtitles, audio, the options), nor what
  follows be gone to: letters, or a controller's other buttons (0035). The arrows were
  the seek and the volume, which a television's remote has keys of its own for.
- In the app, the button for filling the screen did nothing: the app has the whole
  screen and gives the page none to ask for.
- And for a finger: a phone held upright has no room in the player's bar for the lists
  of tracks, and no key for them, so there were no subtitles to pick there at all.

## Decided

What the apps people know on a television do (Netflix, YouTube, Plex, Kodi, Jellyfin's
own for Android TV) is the same in all of them, and is what is done here: above the first
row is the bar; in the player the buttons are a row the arrows go down to; the middle key
on a field brings the keyboard. None of it is a mode to switch on: it is where the arrows
lead, for the keyboard and a controller as well.

- **The grid: `up` from the first row is on the bar** (`browse::BarItem`): on the name of
  where the user is, or the first thing there. `left` and `right` go along it, the names
  and then the signs; `enter` does what a click does; `down` and what goes back return to
  where the keys were. From a search's field too, which had only `down` before. No card
  has the ring meanwhile (the One Ring Rule).
- **A page: `left` and `right` go along its buttons** from its own card, and `enter`
  presses the one they are on: play, from the start, watched, favourite. Kept by which
  button it is, not its place: marking something watched takes one button away.
- **The form: the arrows go on from the last field to "Sign in" and "Use a code from
  another device"**, and round. `enter` on the second asks for a code. Typing still goes
  to the field the keys were on last.
- **The player: the keys go onto the bar's buttons** (`BarButton`, in the order they
  stand). `left` and `right` along it, what accepts presses, `up` and what goes back
  return to the picture, where the arrows seek again. A list opened from there has the
  keys until it closes, and then its button has them again. The bar going out of the way
  takes the keys back to the picture.
  - **`tab` is the way onto it everywhere.** Where the device sets how loud it is with
    keys of its own (`platform::own_volume`: in the app for Android), **`up` and `down`
    are too**, and are not the volume: a remote has no `tab`.
  - A click was already what each button did; now one function does it for both
    (`bar_press`), and the bar is drawn from the list the keys go along.
- **The pointer and these**: while the keys are on a bar, they are on what the pointer
  comes over (0074). The pointer alone does not put them there: under a pointer resting
  on the player's bar the arrows would stop seeking.
- **The app brings the system's keyboard for the middle key on a field**, where nothing
  can be touched (`Main.java`). It knows a field has the keys without being told: GPUI
  keeps what it types into read-only until one has. While the keyboard is up the remote
  is the keyboard's, and "back" puts it away.
- **The app gives the page what the keyboard leaves.** From Android 15 an app's window
  has the whole screen, the keyboard lies over it, and the page in it is told nothing:
  its lower half was under the keyboard, on a phone as on a television. The app now
  makes the page's room smaller by the keyboard's height, as a browser does.
- **The form is laid out in the part of the window that shows**
  (`Window::visual_viewport_bounds`). Where something can be touched, GPUI keeps the
  page as high as it was under a keyboard and says which part is still seen; elsewhere
  the page itself gets smaller. The form takes both the same way, in a browser on a
  phone too.
- **Under a keyboard the form is the one field**: lower than 360, it has the field
  that is typed into and nothing else, as with the board of keys (0035). That is a
  television, half of whose 540 its keyboard covers, and a phone held wide.
- **Enter in a field goes on to the next empty one**, and from the last it signs in,
  with no password too. It signed in from any field before, and said what was missing:
  a keyboard on screen has one key for going on, and the form answered it with a
  complaint, or sent off a name with no password.
- **A remote's keys for what plays** do what they say (`mediaplaypause`, `mediarewind`,
  `mediafastforward`, `mediatracknext`, `mediatrackprevious`, as a browser names them
  where it hands them over).
- **No button for filling the screen where there is no such thing**
  (`picture::can_fullscreen`): in the app, and on a phone of Apple's.
- **In a narrow window the options lead to the lists of tracks**, "Subtitles" and
  "Audio" first, where the bar has no buttons for them.

## Left out

- Showing the password with a remote, and the size of everything from the form: both
  have a key and a controller's button, and the size is in Settings once signed in.
- A remote's other keys (menu, captions, the numbers, the coloured ones).
- Blitfin's own board of keys for a remote. It stays a controller's: a television has a
  keyboard of its own, which talks and listens too.
- A row of cards still does not move under a finger drawn along it (0080).

## How it was checked

`cargo test`: the keys onto the player's bar, along it, a list from it and back; the
options of a narrow window; the form's buttons under the arrows; enter from field to
field.

In a browser without a window, 960 by 540, arrows, `enter` and `escape` only: onto the
bar from home, a library opened from it, onto it again from there and from a page (on
the library the page is in), the list of more from the face; a page's buttons, a
favourite made and unmade; the search from the bar, typed into, the bar from its field
and back, the first card found. The player, told it is in the app: `down` onto the bar,
pause, along to "Audio", a track picked from its list, the options, `up` and a step
forward, "back" out.

On the SDK's emulator with no window, the device the size of a television with nothing
to touch (the page sees no pointer at all), Android 16, WebView 133, `adb shell input
keyevent` for the remote:

- The form: the middle key on a field brings Android's keyboard, and the field stands
  alone over it; letters touched on it arrive; its own enter goes on to the name, to
  the password, and signs in; "back" puts it away and leaves the app in front. With
  the fields filled in: down to "Sign in", and the middle key signs in.
- Home: `up` onto the bar, along to "Shows", the middle key opens the library; a show's
  page, along its buttons. Along to the search: the middle key opens it, once more
  brings the keyboard, what is typed is looked for and shows over the keyboard, "back"
  puts the keyboard away, `down` is on the first card found.
- The player: `down` onto the bar, the middle key pauses, along to the options (no button
  for filling the screen), their list, "back", `up`, a step forward. The keys for
  play, rewind and forward do that, once each.

And the pretend phone, by touch: held wide, a field touched stands alone over the
keyboard and the keyboard's enter goes on; upright, the whole form stands over it. The
search and what it finds over the keyboard. In the player, upright, the options begin
with "Subtitles" and "Audio", and the first lists the episode's five.

**Not tried**: a real television, whose keyboard is one for a remote (the pretend
device has a phone's, which only a touch works). A game controller on Android, where
its middle button may come twice. Android before 15, where the system makes the
window smaller itself (the app then adds nothing, by its arithmetic; no such device ran).

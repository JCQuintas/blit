# 0045: Surround sound can be handed to a receiver undecoded

Status: accepted (2026-12-10); its switch is a row of the player's options since 0078,
not the last of the audio's list. Plan §6.3 ("audio passthrough setting") and §5.6 (what a
player cannot do is hidden by asking the player, not by `cfg` in UI code). ADR 0011 left it
out.

## Decision

- **One switch, last in the audio list of the player's window**: "Pass through to a
  receiver". The list is where the audio is chosen already, it has a button on a
  controller (north) and a key (`shift-a`), and no button is left for a list of its own.
  Where a file has one audio track the list now shows for the switch alone.
- **`Player::set_passthrough` and `Player::can_pass_through`**, both with defaults that do
  nothing: the window offers the switch only where the player says it can, so a player
  without it (a browser's) shows none.
- **mpv is told `audio-spdif=ac3,eac3,dts-hd,truehd`**, or nothing. It takes hold at once,
  in the middle of a file too. What the audio device refuses mpv decodes as before, and
  sound of any other kind is decoded whatever the switch says.
- **The title says "sound passed through" when it happens**, not when it is asked for:
  the player reports it (`PlayerEvent::AudioPassedThrough`, from the format mpv opened its
  audio output with), and a scripted run prints it as `passed=`.
- **Blitfin keeps the switch** among its settings (`audio-passthrough`), through two new
  defaults of `Source`. Blit keeps nothing between runs, this included.

## Verification

2026-12-10, macOS.

- Tests on real mpv with a clip whose sound is Dolby Digital
  (`crates/player-mpv/tests/media/surround.mkv`): not asked, nothing is said; asked in
  the middle of the file, the sound is passed on and the file plays on; taken back, it is
  decoded again; asked before the file, it holds for it; a clip with AAC sound is decoded
  whatever was asked. The audio device of these tests is mpv's null one, which takes
  anything.
- Window tests with the fake player: no list for one track where the player cannot; where
  it can, north and accept on a controller switch it on, the source is told, and the
  title says so only once the player does; with tracks it is the last row, and `a` goes
  round the tracks without it; what the source kept is told to the player at the start.
- Blit, scripted (no sound, so the null device again), a 20 s clip with Dolby Digital
  5.1: as it is `passed=false`; `shift-a down enter` and `pad:north down pad:accept`,
  `passed=true` and playing on; on and off again, `passed=false`; the two-language test
  clip (AAC) with the switch on, `passed=false`. In the pictures: the title with "sound
  passed through", the switch checked, the controller's legend.
- Blitfin against the test server, a movie: switched on by controller, `1` is kept; the
  next run opens with the switch checked (picture); switched off by the keys, `0`. The
  earlier controller runs of the player go as before, but that north now opens the list
  on a file with one track.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **Nobody heard it.** No receiver was connected: that a real audio device takes the
  sound, and that a receiver's display then names the format, is for a person
  (`docs/qa-checklist.md`).
- Run on Linux since, under sway (`docs/linux-runs.md`, at `188c72b`).
- One switch for every format. A link that carries fewer (optical: Dolby Digital and DTS
  without its extension) gets the others decoded where the device says no; a television
  that says yes and plays nothing is not helped. A list of formats when somebody needs it.
- The volume keys and mute still move the window's volume while sound is passed through,
  and change nothing: it is the receiver's then.
- The test server has no such sound, so Blitfin never passed any through; the window is
  the one Blit showed it in. A conversion's sound was not tried either, and the server is
  not asked to keep DTS or TrueHD when it converts.
- Blit has no way to start with it on.

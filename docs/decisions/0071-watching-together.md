# 0071: Watching together

Status: accepted (2026-12-25), built in stages; "Made so far" says how far it is, and "Not
tried" what nobody has seen work.
Asked for as "do we have a \"watch together\" feature? does jellyfin has it?" and then
"start on it". The server has it and calls it SyncPlay; the plan left room for it and built
none (PLAN.md §1.2, §5.2 to §5.4).

## How the server does it

Seen on a 12.4.0 server, message for message, with two users and two sockets (the calls
are in the checked-in spec; the live test `every_member_of_a_group_is_told_the_same` keeps
what follows true):

- **A group** is made by one user (`POST /SyncPlay/New`) and joined by others
  (`/SyncPlay/Join`, from `GET /SyncPlay/List`). Its members are users, by name: two
  devices of one user count once. The last one out ends it. A user's policy says whether
  they may make groups, join them, or neither.
- **Nothing is applied by the one who asks.** Play, pause, a seek, another item: each is a
  call (`/SyncPlay/Unpause`, `Pause`, `Seek`, `SetNewQueue`, `NextItem`), and the server
  answers every member over the socket, the one who asked too.
- **`SyncPlayCommand`** says what all do: `Unpause`, `Pause`, `Seek` or `Stop`, the place
  in the item, and `When` by the server's clock. For playing, `When` is half a second
  ahead; for the rest it is the moment the server decided.
- **`SyncPlayGroupUpdate`** says the rest: the group joined or left, who came and went,
  the group's state (`Idle`, `Waiting`, `Paused`, `Playing`), and the queue: the items,
  each with an id of the queue's own, which one is playing, from where, and as of when.
- **Each member plays its own stream** and says when it can (`/SyncPlay/Ready`) and when
  it has to wait for data (`/SyncPlay/Buffering`). While anybody is not ready the group
  waits: after a new item and after a seek, everybody is told to play only once all have
  said they are ready; a member short of data has the others paused meanwhile. A group
  that was paused before a seek stays paused after it.
- **The next item** is asked for by whoever gets to the end (`/SyncPlay/NextItem`, naming
  the entry that ended): asked again for an entry that is over, nothing comes of it, so
  every member can ask.
- **The queue is said whole every time** (`PlayQueue`, with a `Reason`). Something added
  (`/SyncPlay/Queue`, `Mode` `QueueNext` or `Queue`), another order
  (`/SyncPlay/SetShuffleMode`) and how it goes round (`/SyncPlay/SetRepeatMode`) come as
  the same message a new queue comes as, with what plays still the entry it was and where
  the group had got to in it: only the reason tells a member not to start over
  (`GroupQueue::anew`). An order that is drawn keeps what plays first; taken back, the
  order there was is there again.
- **What repeats is begun once for each member that asks.** With one item going round
  (`RepeatOne`, or `RepeatAll` over one item) the next is the same entry, so the server
  cannot tell the second member's question from a new one: it sends the queue again and
  waits for all to be ready again. A member is told to start the same thing twice in a
  moment (seen 2026-12-25, 12.4.0; `crates/jellyfin/tests/live.rs` holds it to that).
- **The clocks** are compared through `GET /GetUtcTime` (`ServerClock`, ADR 0015), and
  `/SyncPlay/Ping` tells the server how long a message takes to get to a member.
- **Who says it is ready and plays is told nothing more.** The server takes such a member
  to have caught up by itself, and tells only the others to play on. One who says it is
  ready and stands is always answered: to play with all, to pause, or to go where the
  group is.
- **Who joins a group that plays** has it wait: the others are paused, the one who came is
  sent the queue with where the group is, and all are told to play once that one is ready.
- **Who does not watch** says so (`/SyncPlay/SetIgnoreWait`) and is not waited for: the
  others are told to play after a seek without it.

## Decision

- **`jellyfin::group`** (`crates/jellyfin/src/group.rs`) is what is sent and what is
  read, and nothing else: the calls, and `GroupMessage::read` for the two kinds of socket
  message. The queue's own ids become `QueueId`s, which were made apart from item ids for
  this (PLAN.md §5.1).
- **`player`** gets the authority the plan names (§5.2): in a group, what the user asks of
  the player goes out as a request and is not applied; what the server says is applied at
  its moment; waiting for data and being ready are reported; and playback is kept in
  step with where the group is by playing a little faster or slower, or by a jump when it
  is far off. It knows nothing of Jellyfin: requests go out through a function it is
  given. Blit never has it.
- **Blitfin** puts the two together: a list to make, join and leave a group, the group's
  queue as what plays, the reports, the clock, and who came and went said on the screen.
- **Left for later**: entries of the group's queue taken out or moved, and the queue
  shown as a list; a series, a season or a playlist added whole; playing on without a
  slow member as somebody's own choice; and music.

## Made so far

- 2026-12-25: `jellyfin::group`, with the calls added to the generated client
  (`tools/codegen` learnt the one call that succeeds in two shapes), unit tests of the
  messages as a 12.4.0 server sent them, and the live test of two users in one group.

- 2026-12-25: the authority, `player::GroupAuthority` (`crates/player/src/group.rs`),
  and what it needed of the seam, which nothing had used in earnest before:
  - `PlaybackCommand::Group` is what the group says, with the moment by this machine's
    clock. Playing that is still ahead is scheduled, and whatever the group says next
    takes back what was scheduled (`AuthorityCtx::cancel_scheduled`): a pause that comes
    before the moment must not be followed by the playing.
  - What is asked for here goes out as a `GroupAsk` through the function the authority is
    made with and is not done. How loud it is, the tracks, and to stop watching are this
    member's own. A speed is turned down, and the window says why
    (`SessionEvent::CommandRejected` is shown now, which it was not).
  - What the group plays is loaded paused and waits; "ready" goes out when the player has
    the item, and after a seek the group asked for.
  - A wait for data is told to the group only once it has lasted a second
    (`AuthorityCtx::wake_at`, `PlaybackAuthority::on_wake`): a shorter one is caught up
    with, and nobody else is held back for it.
  - Playback is kept where the group is on every position the player reports: within a
    tenth of a second it is left alone, up to a second off it runs up to a quarter faster
    or slower until it is there, further off it goes there in one step.
  - When an item ends the group is asked for the next, and the queue waits to be told
    (`PlaybackAuthority::advances`): nothing is handed to the player ahead of time.
  - The window (`app::PlayerView`) does what was put off when its moment comes, which
    nothing did before; `set_authority` and `play_as_told` are how Blitfin hands it to
    a group, and `PlayerOptions::told_what` keeps it from starting anything by itself.

- 2026-12-25: Blitfin's part (`crates/blitfin/src/together.rs`, `root.rs`, `browse.rs`).
  - **Where it is.** "Watch together" in the list of more, which is where the server's
    own client has it too, among what is to be had at the top right. It lists the
    server's groups, each with who is in it, to join, and before them "Start a group"
    (named "<user>'s group", as that client names it). In a group the row says which, and
    opens what there is to do about it: stay, go back to what the group plays, leave. A
    sign with how many are in it stands beside the face while the user is in one, and
    opens the same. Who came and went is said over whatever shows, as a message from the
    server is.
  - **What is picked plays for all.** In a group, picking something opens no player: the
    group is asked to play it, from where the one who picked had left it, and it comes
    back from the server as what the group plays, for everybody alike. The player that
    opens for it has the group as its authority; what the server said of the queue's
    items is asked for once (`/Items` by id), and what a user may not see is left out.
  - **Leaving the player is not leaving the group.** Who goes back from the player stops
    watching and tells the server not to wait for them; the group plays on, and the list
    has "Watch what the group plays" to come back by. Where the group is by then is
    reckoned from what the server last had all members do, which is kept by one who does
    not watch too (`together::where_now`). When the last item ends, the player goes and
    the member watches on: what somebody picks next plays for them.
  - **The clock** is taken when a group is joined, three times a second apart and then
    once a minute, and each time the server is told how long a word takes to get here.
  - **What is asked of the server is asked in order**, one call after the other: that an
    item ended has to arrive before the word that the next is ready. What somebody did
    by hand and the server turned down is said on the screen; the rest is logged.
  - **Ready means standing.** A member that has waited for data pauses before it says it
    is ready, and says that it stands (`GroupAuthority::ready`). It first said that it
    played, as the server's own client does; two members short of data at once then
    ended with one of them stopped for good, by a pause that was on its way while the
    server told only the other to go on.
  - `node web/together.mjs` is the check: two users of the test server in two browsers
    without windows. One starts a group, the other joins; a film one picks plays for both;
    one pauses, the other plays on and skips ahead; one leaves the player and comes back;
    one leaves the group and joins it again while it plays. After each it says how far
    apart the two are, and fails beyond half a second. On 2026-12-25: between 0 and 40
    milliseconds at every step (Chromium 159 on macOS, both on one machine).

- 2026-12-25: the same with mpv itself (`crates/blitfin/tests/together.rs`, skipped
  without `BLITFIN_TEST_SERVER`): two users, each a session with the group's authority
  over an mpv that plays into nothing, and the real server between them. One picks the
  long film, pauses; the other plays on and goes two minutes in. Run three times: 0 to
  12 milliseconds apart while playing, also after the seek, and at the very same picture
  when paused. What stands between the server and a session there is the test's own; the
  program's is what the browsers try.
  - It showed two members paused up to an eighth of a second apart: each plays on for as
    long as the word to pause takes to get to it, and only one further than a tenth of a
    second from the group's place went there. A member that is told to pause goes to the
    group's place now unless it is within 20 milliseconds of it, as the server's own
    client always does.

- 2026-12-25: the group in the player itself. Beside the name of what plays stands the
  sign the grid has beside the face, with how many are in the group, where services that
  have this put it; it goes away with the controls. It opens a list, "Watching together"
  (`shift-g`): which group and with whom, "Stay in the group", "Leave the group". A
  controller, whose buttons are all taken there, gets to it by a row of the options, as
  it does to the small window. Leaving plays on, alone: the player is its own again when
  the server says the group is left. The player knows of no server for it: a program
  says who watches along (`app::Company`, `PlayerView::set_company`) and hears
  `app::LeaveGroup`. Drawn in `design/` first (`player?group`, `home?together`,
  `home?group`), which had nothing of groups.
  - Tried: `app`'s test with the pointer, the keys and a controller; a step more of
    `web/together.mjs`, where one leaves from the player and a pause of theirs is
    nothing to the other, who plays on; and all the lists about a group, the grid's and
    the player's, gone through with a pretend controller in a browser without a window
    (`web/look.mjs --pad`): a group started, something played in it, the group left from
    the player's options, started again and left from the grid's list.

### What it brought up in the page

Two things that had nothing to do with groups made two pages unable to keep time, and were
found by the check above:

- **A subtitle line was told its place without end.** The browser's player moves a line
  clear of the controls as it comes on. Being told is a change the
  browser reports as it reports a line coming on, so the line was told again: over a
  million times in ten seconds, whenever a subtitle showed while the controls did, with
  the page answering nothing meanwhile. A line is told once as it comes on now
  (`Element::place_lines` in `crates/player-html`).
- **Everything that runs before `main` ran at every call into the program.** GPUI lists
  its actions that way, some hundreds, and the linker, finding no call to
  `__wasm_call_ctors` in the program, put one before every function the page can call. The
  page's `main` calls it now, once; it had been about a third of what the page's own
  thread did while something played (34 % in one profile, 28 % of the busy time in
  another, 2026-12-25), and is none of it since.

- 2026-12-25: the group's queue, added to and gone round. While a group plays, the list
  of more has "Play next" and "Play last" for the card the selection is on, after "Play
  from the start": a movie or an episode, which is put after what plays or after all of
  it, and a plate says so to who did it. What plays plays on for everybody. A pick as
  before still replaces what the group plays, as the server's own client has it. The
  lists about the group, the grid's and the player's, have two rows before the one to
  leave, while the group plays something: "Shuffle", a switch, and "Repeat", which says
  "Off", "All" or "One" and goes on to the next when picked. The list stays open and says
  how it is once the group has it; the player's opens on "Stay in the group" whatever is
  on in it.
  - `jellyfin::group`: `group_add`, `group_shuffle`, `group_repeat`, and
    `GroupQueue::{anew, shuffled, repeat}` read from the message.
  - `player`: `PlaybackCommand::Requeue`, the queue made over around what plays
    (`Queue::relist`). The group's authority takes it from the group only, as it does
    `SetRepeat`, which the session needs to know: at an item's end it stays for what is
    to come and is over where nothing is.
  - `PlayerView::play_as_told` got `anew`: the entry that plays already plays on with the
    new queue around it, and is started over only where the group begins it again.
    `app::LeaveGroup` became `app::GroupWish` (`Leave`, `Shuffle`, `Repeat`), and
    `app::Company` says how the group plays.
  - Tried: the server's answers in `crates/jellyfin/tests/live.rs` (added last and next,
    drawn and taken back, round one and round all, the next asked for twice); `player`'s
    and `app`'s tests with pretend players; mpv itself twice over
    (`crates/blitfin/tests/together.rs`): an episode added while another plays, with
    nothing loaded and nothing asked of the group (0 ms apart), over its end to the one
    added (20 ms apart), and round the same one, begun twice by the server (10 ms apart);
    three steps more of `web/together.mjs`: one leaves the player, puts a film after what
    plays, which plays on unheld for the other; shuffle and repeat set from the grid's
    list and taken back from the player's, which knew them from the group; and "next" in
    one player brings both to the film that was added (0 ms apart). A pretend controller
    went through the new rows in both lists and "Play next" (`web/look.mjs --pad`).
  - Drawn in `design/` first: `home?add`, and the rows in `home?group` and
    `player?group`.

## Not tried

- **Two windows of the program itself in one group, by ear.** Two of them on Linux, as
  two users of the test server on another machine, showed the same frame of the film in
  four pictures of four: playing, after a pause, after going ten seconds ahead
  (2026-12-26, `docs/linux-runs.md`). With sound, and by a person, is in
  `docs/qa-checklist.md`.
- **A member that has to wait for data** in earnest: the authority's part is tested with a
  pretend player, and happened by accident in the browsers before the page kept time.
- More than two members, members far from the server, a member whose connection is slow
  in earnest, and a controller that is a real one on the new lists (a pretend one went
  through them all).

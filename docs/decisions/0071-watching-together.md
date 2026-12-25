# 0071: Watching together

Status: accepted (2026-12-25), being built in stages; "Made so far" says how far it is.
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
- **The clocks** are compared through `GET /GetUtcTime` (`ServerClock`, ADR 0015), and
  `/SyncPlay/Ping` tells the server how long a message takes to get to a member.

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
- **Left for later**: the group's queue edited (add, remove, move, shuffle, repeat),
  playing on without waiting for a slow member (`SetIgnoreWait`), and music.

## Made so far

- 2026-12-25: `jellyfin::group`, with the calls added to the generated client
  (`tools/codegen` learnt the one call that succeeds in two shapes), unit tests of the
  messages as a 12.4.0 server sent them, and the live test of two users in one group.

## To come

The authority in `player`; Blitfin's list and wiring; two browsers without windows in one
group (`web/`), kept in step; the hand tests, `CLAUDE.md` and the changeset.

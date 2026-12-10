# 0019: The store, and keeping a sign-in

Status: accepted (2026-12-04). Starts the `store` crate of the plan (§4.1) with the one thing
needed now, and closes the first gap of ADR 0014.

## Decision

- **`crates/store` remembers the servers signed in to and as whom.** The list (server id,
  address, name, users by id and name, most recent first) is one JSON text under the key
  `servers` in a `KvStore`. Each access token is a secret of its own in a `SecretStore`, under
  `token:<server id>:<user id>`. The list never holds a token, so it can be read, shown and
  repaired without one.
- **It depends on `platform` for the storage traits**, and on nothing that knows a server or a
  UI. The plan draws `store` and `platform` side by side; the traits live in `platform`, so
  this one arrow between them exists.
- **A server is known by the id it gives itself**, not by its address, which may change. The
  address in the list is where it was reached last.
- **Blitfin signs in with what is kept.** It asks the server who it is (no sign-in needed),
  looks for a kept sign-in of that user name on that server, and asks the server whether it
  still takes the token. If so, no password is needed and none is read. If the server refuses
  it, the token and the user are removed and the password is used. After a password sign-in the
  new token is kept. `BLITFIN_PASSWORD` is therefore only needed the first time.
- **With no server named, it is the one of last time** (added later the same day): Blitfin
  started without `--server` and `--user` takes the first server of the list and the first user
  of that server, which are the most recent, and signs in as above. With nothing in the list
  it says how to start. Tried: no arguments after earlier runs opens home on the kept sign-in;
  no arguments with fresh settings says so; one of the two options without the other is
  refused.
- **User names are matched exactly as typed before.** Whether a server tells "Ana" from "ana"
  was not checked; a miss only costs one more password sign-in.
- **Tokens go to the system's keychain**, under the service `dev.jcquintas.blitfin`.
  `BLITFIN_SECRETS=file` puts them in plain files instead, in `secrets` under the settings
  directory. That is for machines without a keychain and for scripted runs; it happens only on
  request. The directory and the files are made for their owner alone on Unix
  (`platform::storage::FileSecrets`), and nothing is encrypted.
- **Failing to keep a sign-in is not failing to sign in.** It is logged, and the password is
  needed again next time.
- **A list that cannot be read is started anew**, with a warning. Fields a later version adds
  are ignored by this one.

## Verified

- `crates/store` tests: order, no duplicates, a changed address, tokens only among the secrets,
  forgetting, an unreadable list, a list with unknown fields. `platform` tests: file secrets
  behave like the others and get mode 0600 in a directory of mode 0700.
- Blitfin against the local 12.4.0 server, with `BLITFIN_SECRETS=file` and a settings directory
  of its own:

| Run | Result |
|---|---|
| with the password | got in by password; list and token written, the token only in `secrets` |
| without the password | got in on the kept sign-in |
| token file overwritten with nonsense, no password | refused with "the server no longer takes the kept sign-in; the password goes in BLITFIN_PASSWORD"; token and user gone, server still listed |
| with the password again, then without | by password, then kept |
| two copies at once from the same settings | both on the kept sign-in; the first went on playing and none of its reports was refused |

## Not done, not verified

- **The keychain path was not run by Blitfin.** `KeychainSecrets` has its own opt-in test
  (ADR 0012); the scripted runs here used files so as not to write to a real keychain. On macOS
  a rebuilt development binary may be asked for permission to read an entry an earlier build
  wrote.
- No settings, no remembered track choices, no "last used" beyond the order of the list.
  (Since then: the quality picked, ADR 0032; the tracks picked for a series, ADR 0041.)
- Nothing shows the list yet, and there is no signing out. (A form for the first sign-in
  came with ADR 0028; with nothing in the list, it is shown instead of a message.)
- Two programs signing in at the same moment can lose one of the two list entries (not its
  token): the list is read, changed and written without a lock.
- A kept sign-in that the server refuses for a reason other than "unauthorized" (a network
  error, say) stops the start; it is not treated as a reason to ask for the password.

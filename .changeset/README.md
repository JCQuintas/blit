# Changes waiting for a release

Each file here but this one says, in one short line for whoever uses the programs, what a
change brings, and whether it is a `patch`, a `minor` or a `major` one. What it brings,
not how it works or every part of it: the line is read in a list of them, in the release's
notes. `npx changeset`
asks and writes one (after `npm ci`), or write it by hand:

```md
---
"blit": patch
---

Subtitles no longer vanish after a seek.
```

`blit` is the one name to use: Blit and Blitfin share a version. What happens to these
files on the way to a release is in `docs/decisions/0061-releases-from-changesets.md`.

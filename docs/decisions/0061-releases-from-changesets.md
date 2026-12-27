# 0061: Releases from changesets

Status: accepted (2026-12-24); a release sends the page as a container image too since
0079, has the Android package since 0082, once its key is among the secrets, and the
app for iOS as a file nobody signed since 0084. The
repository has a home, `github.com/JCQuintas/blit`, and
plan §6.6 wants packages for the three systems and the page out of CI. Nothing was ever
released. What a release is made of and when was asked for as "changesets": files that say
what changed, gathered into a version by a pull request. And with the actions changesets
itself has for it, not ones written here.

## Decision

- **Blit and Blitfin share one version**, as they share a workspace: `[workspace.package]`
  in `Cargo.toml`, which every crate takes. A release is of both, and of the page.
- **Changesets keeps it** (`@changesets/cli`, an npm package: it knows nothing of Cargo),
  the way its guide has it for what is not published to npm ("Beyond npm"). So the
  version's home is a `package.json` at the top, private, never published, named `blit`
  after the repository, and `.changeset/config.json` says that private packages are
  versioned and tagged. `tools/release/version.mjs` writes that version into `Cargo.toml`
  and `Cargo.lock`; `--check` fails where the three differ, and CI runs it. The version in
  `Cargo.toml` is not edited by hand.
- **A change that somebody using the programs would notice comes with a file in
  `.changeset/`**: a few plain sentences for that somebody, and `patch`, `minor` or
  `major`. `npx changeset` writes one, or a hand does (`.changeset/README.md`). What they
  say becomes `CHANGELOG.md` and the text of the release.
- **`.github/workflows/release.yml` is the workflow that guide gives for this**
  ("Publish Git Tags Only"), with its three actions, on every push to `main`:
  - `changesets/action/select-mode` says which of three it is. Files wait: "version". None
    wait and the version `package.json` has is not tagged, which is what merging the pull
    request below leaves: "publish". Otherwise "none", and nothing more runs.
  - `changesets/action/version` opens a pull request, "Release the next version", or
    brings it up to date: the files taken out, the version raised by the biggest of them,
    `CHANGELOG.md` written. It runs `npm run bump`, which is `changeset version` and then
    the script above. **Merging that pull request is what releases.**
  - `changesets/action/publish` tags the version (`v<version>`; for a private package
    that is all `changeset publish` does) and makes the release on GitHub, with what
    `CHANGELOG.md` says of the version.
- **Between the first and the last are the builds, which are this repository's own**:
  what `tools/package/` makes by hand, each on a runner of GitHub's. The disk images of
  `macos.py` on the oldest macOS there is a runner of (the libraries are Homebrew's, so
  that is the oldest the result runs on; Apple silicon), the zips of `windows.ps1`, the
  Flatpaks of `flatpak.sh` in a privileged container of Arch as they were built before
  (`docs/linux-runs.md`), and `target/web` as CI builds it, in one `.tar.gz`. The last job
  waits for all of them, so nothing is tagged where a build failed, and sends the files
  into the release right after the action made it, with `SHA256SUMS`.
- **A pull request that changes how packages are made runs the builds too, and nothing
  after them** (`release.yml` itself, `tools/package/`, `tools/release/`, `web/build.sh`):
  no tag and no release, and what was built is among the run's files for a while. So a
  change there is tried before it is what a release depends on.
- **libmpv for Windows is the mpv project's own build of its release 0.42.0**, the version
  the other systems have, fetched from that project's releases by the runner and checked
  against the SHA-256 GitHub gives for the file. Not the build of the day that the virtual
  machine got (ADR 0060): that one changes its name with every build and cannot be named
  ahead.
- **The repository's objects are SHA-256**, because its home on GitHub was made that way
  (a choice GitHub has offered for new repositories since December 2026, in preview) and
  Git moves nothing between a repository of one kind and one of the other. The history
  had been SHA-1: on 2026-12-24 its 146 commits were written anew, each with the people,
  the times, the message and the files it had, and signed again. Every commit got a new
  id by that. The ids the documents quote were changed to the new ones. Two commit
  messages quote old ones and stay as they are: `2f1bef1` there is `85c3ef8` now, and
  `bb0b3c3` is `79929c2`.
- **It starts at 0.0.0 with one file waiting**, which says "minor": the first pull request
  is for 0.1.0, and nothing is released before somebody merges it. Without that file the
  first push would have tagged and released at once.
- **The token is the one every run is given**, and no job has more of it than the guide
  gives it: the one that opens the pull request may write to the repository and to pull
  requests, the last one to the repository, the others may only read. The three actions
  are named by the commit their release 2.2.0 is.

## Tried

2026-12-24, on the Mac, in scratch copies whose remote was a folder beside them; nothing
reached npm or GitHub.

- `npm run bump` took the file out, wrote 0.1.0 into `package.json`, `Cargo.toml` and the
  twelve crates of ours in `Cargo.lock`, and wrote `CHANGELOG.md`; `--check` agreed.
  `cargo metadata --locked` takes the lockfile as the script leaves it.
- `changeset publish-plan`, which is what the first action reads: one entry, "tag-only",
  after the version step; none once the tag exists, also where it exists only at the
  remote, as in a fresh checkout.
- `changeset publish`: makes the tag `v0.1.0`, publishes nothing, and writes for the
  action which tag it made.
- `actionlint` (with `shellcheck`) finds nothing in either workflow.
- The history written anew, before it took the old one's place: every commit compared
  with the one it was made from, byte for byte in who, when and message, and file by file
  in what it holds; 146 signatures good; `git fsck --full --strict` clean. In its place:
  both checkouts clean, format, lints and the 295 tests as before, and cargo reads the
  repository where it does (a build script run again, a package's files listed).

## The first runs

2026-12-24, the push that put `main` on GitHub (`82ce0cc`). Actions takes a SHA-256
repository: checkout, the three actions of changesets and the pull request they open.

- **Release**: green in under a minute. "version" was the mode, and pull request 1,
  "Release the next version", has 0.1.0 in `package.json`, `Cargo.toml` and the twelve
  entries of `Cargo.lock`, `CHANGELOG.md`, and the waiting file gone. Its text says the
  packages "will be published to npm": the action's own words for every repository, and
  not so here.
- **CI**: the page, the browser's lint and Windows green; Linux and macOS each failed one
  test of `player-mpv`, a different one.
  - Linux: sound was not handed on undecoded when asked in the middle of a file. Ubuntu
    24.04 has mpv 0.37, and mpv goes by `audio-spdif` at once only since 0.41 (its
    `filters/f_decoder_wrapper.c` marks the option for it from that release on). The job
    runs on Ubuntu 26.04 now, whose mpv is 0.41, and `docs/building.md` says what an older
    one does.
  - macOS: playback at twice the speed measured 1.695. Taken first for the file not being
    under way yet where the measuring began, which was moved two frames in; that was
    green twice and then measured 0.581 at half the speed. The player stamps a position
    with the clock when it learns of it, a moment after it was true, and reports four a
    second: the test divided two reports half a second apart, where a tenth of a second
    more before either is the whole 15% it allows. It reads every position the player
    kept now, one a frame, and takes the middle one of what every two of them far enough
    apart say. The Mac here never failed either way, with twelve of the test's programs
    at once; on GitHub's the old measuring failed two runs of four and the new one none
    of six, run one after another on pull request 2.

  With both, all of CI is green on pull request 2.
- **The builds**, the same day, on pull request 2, which is what made them run on a pull
  request at all (above): all green the first time, the slowest in eleven minutes.

  | job | made |
  |---|---|
  | macOS (`macos-15`, Apple silicon) | `Blit-0.0.0-arm64.dmg` of 38 MB and `Blitfin-0.0.0-arm64.dmg` of 42 MB; each program with 50 libraries, "for macOS 15.0 or later" |
  | Windows (`windows-latest`, Server 2025) | `Blit-0.0.0-windows-x64.zip` of 66.3 MB and `Blitfin-0.0.0-windows-x64.zip` of 69.3 MB, the libmpv fetched being the one the workflow names |
  | Flatpak (Arch in a privileged container on `ubuntu-24.04`) | `Blit-0.0.0-x86_64.flatpak` of 10.2 MB and `Blitfin-0.0.0-x86_64.flatpak` of 12.5 MB: what the ones built by hand were (`docs/linux-runs.md`) |
  | the page | `Blitfin-0.0.0-web.tar.gz`, 4.6 MB to send |

  Nobody ran what was made: that the files are there and as big as the ones made by hand
  is all this says.
- **The first release**, the same day: pull request 1 merged (`68799bc`), "publish" the
  mode, the four builds green in twelve minutes, and the last job, which had never run,
  in under one. It tagged that commit `v0.1.0`, made the release with the changelog's
  entry for its text, and sent the seven files and `SHA256SUMS`: two disk images, two
  zips, two Flatpaks and the page, each named with 0.1.0. What `SHA256SUMS` says of each
  is what GitHub itself says the file is.

## Left

- **SHA-256 repositories are a preview on GitHub**, "subject to change", and its pages do
  not say what of Actions works with them. Tools that read a repository without Git
  itself may not know the format.
- **Nobody has run a package taken from a release**: that the builds end well and the
  files arrive whole is what the workflow shows, and no more. `docs/qa-checklist.md` is
  for what a person tries.
- **CI does not run by itself on the release's pull request**: what the run's own token
  opens starts no workflow unasked. On pull request 1 the run is there and waits to be
  approved (`action_required`). It changes versions and the changelog only, and the
  builds that follow its merge are the check. The guide has the way around it, a token of
  a GitHub App's in the token's place.
- **A release whose files failed to be sent has none until the last job is run again**
  from the run's page: the release is made a moment before its files arrive. Had the
  action failed between the tag and the release, the release would have to be made by
  hand.
- **Nothing is signed or notarized** (ADR 0052, 0060): macOS and Windows ask, or refuse
  until told. That takes an Apple developer account and a certificate for Windows, as
  secrets of the repository.
- **Windows' package is the one ADR 0060 describes**: no controls drawn over the picture
  until GPUI's word is settled. It is built and released all the same, and the first
  release says so.
- **The libmpv the release's Windows package holds is not the one that was run** in the
  virtual machine, and its package has no list of what it was built of.
- **Intel Macs and Linux on ARM get nothing.** Both are one more runner each.
- **Nowhere but GitHub's releases.** Flathub wants a manifest of its own kind, written and
  sent in by a person (ADR 0056). Homebrew and winget want something signed. The page is
  not put on GitHub Pages: there it would share its address, and so what it keeps of a
  sign-in, with every other page of the same account (`docs/web.md`).
- **Nothing asks a pull request for its file in `.changeset/`.** Changesets has a bot and
  an action for that; work goes straight to `main` here for now.
- **Which Ubuntu a job runs on is named**, not "latest": 26.04 where libmpv is installed
  (above), 24.04 elsewhere, where the jobs were written for it.

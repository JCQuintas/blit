# 0061: Releases from changesets

Status: accepted (2026-12-24). The repository has a home, `github.com/JCQuintas/blit`, and
plan §6.6 wants packages for the three systems and the page out of CI. Nothing was ever
released. What a release is made of and when was asked for as "changesets": files that say
what changed, gathered into a version by a pull request.

## Decision

- **Blit and Blitfin share one version**, as they share a workspace: `[workspace.package]`
  in `Cargo.toml`, which every crate takes. A release is of both, and of the page.
- **Changesets keeps it** (`@changesets/cli`, an npm package: it knows nothing of Cargo).
  So the version's home is a `package.json` at the top, private, never published to npm,
  named `blit` after the repository. `tools/release/version.mjs` writes that version into
  `Cargo.toml` and `Cargo.lock`; `--check` fails where the three differ, and CI runs it.
  The version in `Cargo.toml` is not edited by hand.
- **A change that somebody using the programs would notice comes with a file in
  `.changeset/`**: a few plain sentences for that somebody, and `patch`, `minor` or
  `major`. `npx changeset` writes one, or a hand does (`.changeset/README.md`). What they
  say becomes `CHANGELOG.md` and the text of the release.
- **`.github/workflows/release.yml` runs on every push to `main`** and does one of three
  things. Where files wait in `.changeset/`, it opens a pull request, "Release the next
  version", or brings it up to date: the files taken out, the version raised by the
  biggest of them, `CHANGELOG.md` written (`npm run bump`, by `changesets/action/version`).
  Where none wait and there is no release of the version `package.json` has, which is
  what merging that pull request leaves, it builds the packages and makes the release.
  Otherwise nothing. **Merging the pull request is what releases.**
- **The packages are what `tools/package/` makes by hand**, each on a runner of GitHub's:
  the disk images of `macos.py` on the oldest macOS there is a runner of (the libraries
  are Homebrew's, so that is the oldest the result runs on; Apple silicon), the zips of
  `windows.ps1`, the Flatpaks of `flatpak.sh` in a privileged container of Arch as they
  were built before (`docs/linux-runs.md`), and `target/web` as CI builds it, in one
  `.tar.gz`. With them goes `SHA256SUMS`.
- **libmpv for Windows is the mpv project's own build of its release 0.42.0**, the version
  the other systems have, fetched from that project's releases by the runner and checked
  against the SHA-256 GitHub gives for the file. Not the build of the day that the virtual
  machine got (ADR 0060): that one changes its name with every build and cannot be named
  ahead.
- **The tag and the release are made last and together** (`v<version>`, by
  `gh release create`), once every package is there: a build that fails leaves no release
  half filled, and its job can be run again from the run's page.
- **It starts at 0.0.0 with one file waiting**, which says "minor": the first pull request
  is for 0.1.0, and nothing is released before somebody merges it. Without that file the
  first push would have released at once.
- **The token is the one every run is given.** The job that opens the pull request may
  write to the repository and to pull requests; the job that makes the release to the
  repository; the builds may only read. The changesets action is named by its commit.

## Tried

2026-12-24, on the Mac, in a scratch copy with no remote: `npm run bump` took the file out,
wrote 0.1.0 into `package.json`, `Cargo.toml` and the twelve crates of ours in
`Cargo.lock`, and `CHANGELOG.md`; `--check` agreed; `--notes` printed that version's part,
and the newer one's after a second file. `cargo metadata --locked` takes the lockfile as
the script leaves it. `actionlint` (with `shellcheck`) finds nothing in either workflow.
The workflow's deciding step, cut out of the file and run by hand: with the file waiting,
no release due; without it, one due.

## Left

- **No workflow here has run yet as this is written**: not CI, which was written before
  there was anywhere to run it, and not this. What the first runs show goes here.
- **GitHub has to be told to let Actions open pull requests** (the repository's settings,
  Actions, General: "Allow GitHub Actions to create and approve pull requests"), or the
  first job fails saying so.
- **CI does not run on the release's pull request**: what the run's own token opens
  starts no workflow. It changes versions and the changelog only, and the builds that
  follow its merge are the check. A token of a person's in its place would start CI.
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
- **`ubuntu-latest` is 26.04 by now**, and what CI installs was tried on 24.04: the
  workflows name 24.04.

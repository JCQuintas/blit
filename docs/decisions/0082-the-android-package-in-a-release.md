# 0082: The Android package goes into a release, signed with a key that is kept

Status: accepted (2026-12-26). **The key is among the repository's secrets since
2026-12-27** ("created android secrets"), made by the owner, and with it came the line
in `.changeset/` that says a release has the package: before it, the line would have
promised what was not there. **Release 0.3.0, of that day, is the first with the
package** (below: "The first release with it"). Asked for with: "we can then build a
release pipeline for the apk at least, we will need playstore deploy later".

## Decided

- **A job of the release workflow makes it** (`android`, in
  `.github/workflows/release.yml`), from the page the job `web` built: nothing is built
  twice. `tools/package/android.sh --release`, with the JDK and the SDK a runner of
  GitHub's comes with, and still no Gradle (0080). The version of Android it is made for
  is named in the job (`ANDROID_API`), so that a runner with a newer one does not change
  what the package does; only that platform is fetched, and only where the runner has it
  not.
- **It is signed with one key, kept.** Android puts a newer package over an older one
  only if the same key signed both. A key made on the runner at every release (what a
  package for trying has, 0080) would make every update an uninstall first, and with
  that a signing in again. The key is two of the repository's secrets:
  `ANDROID_KEYSTORE`, the file of the key as base64, and `ANDROID_KEYSTORE_PASSWORD`.
  The password reaches the signing tool through the environment, and is on no command
  line and in no log.
- **Without the key there is a package for trying and no more**: signed with a key of
  the moment, kept among the run's files as `trial-android`, and not taken into the
  release, which takes `package-*`. So a pull request from elsewhere, which is handed no
  secrets, still builds; and a release made before the key is there is whole, without
  an Android package, with a warning on the run that says why.
- **The release's package cannot be looked into** from a computer (`android:debuggable`
  is left out); the one for trying can (`chrome://inspect`), which is how it is tried.
- The number Android tells versions apart by is the version's three numbers as one:
  `0.2.0` is 200, `1.4.12` is 10412.

## The key

Made once, on the owner's machine, and put where the job finds it:

```sh
keytool -genkeypair -keystore blitfin.keystore -storetype PKCS12 -alias blitfin \
  -keyalg RSA -keysize 4096 -validity 100000 -dname "CN=Blitfin"  # asks for a password
base64 -i blitfin.keystore | gh secret set ANDROID_KEYSTORE
gh secret set ANDROID_KEYSTORE_PASSWORD                            # asks for the same one
```

`-validity` is in days. An update installs only while the key it is signed with is
good, and that cannot be made longer afterwards, so it is as long as will ever matter:
100000 days, to the year 2300, where Android's own guide has 10000. Tried with a key
made for the trial and deleted after it: `apksigner` takes the package for signed, and
an Android 16 installs it.

The file and its password are then kept somewhere safe, away from the repository.
Without them no update can be signed: whoever has the app would have to take it off and
install anew. With them anybody can sign a package that installs over Blitfin.

## The first release with it

0.3.0 (2026-12-27). The job `android` ran on a runner for the first time, in 18 seconds,
with no warning: it took the key from the secrets, and the release has
`Blitfin-0.3.0.apk`, 5.4 MB, for Android 8 and later, made for API 36. So the job no
longer lets a release go on without it (`continue-on-error` is out): a release that
cannot sign its package is not made. **Nobody has installed that file on a device yet.**

## Left for later

- **The Play Store.** It takes an account of the owner's, a bundle (`.aab`) in place of
  a package, and Google's own signing, to which this key would be the one that uploads.
  For televisions it looks at what 0080 and 0081 made: the banner, and everything
  within a remote's reach.
- F-Droid, which builds from source by its own recipe.

## How it was checked

- `actionlint` on the workflow.
- `tools/package/android.sh --release` on the Mac: with no key it refuses and makes
  nothing; with a key made for the test and deleted after it, the package verifies, is
  signed by that key, is made for API 36 and is not debuggable.

Not tried then: the job on a runner, nor the key itself, which did not exist. So the
job could not hold a release back at first (`continue-on-error`). Release 0.3.0 went
through it (above), and that line is out.

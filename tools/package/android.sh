#!/usr/bin/env bash
# Makes Blitfin's page into an Android package (docs/decisions/0080): target/web inside an
# app that shows it in the system's WebView, for phones and televisions.
# usage: web/build.sh && tools/package/android.sh      into target/package/Blitfin-<version>.apk
# Needs: a JDK, 17 or later (JAVA_HOME, or `javac` on the path), Python 3, and an Android
# SDK with a platform and build-tools (ANDROID_HOME, or where Homebrew puts the
# command-line tools):
#   sdkmanager "platform-tools" "build-tools;36.1.0" "platforms;android-36"
# With the SDK's own tools in the order Gradle runs them, and no Gradle.
# The package is one for trying: it can be looked into from a computer, and it is signed
# with a key made here at the first run (target/package/android-debug.keystore, with the
# password every such key has). A package from another machine does not install over it.
# `--release` after it makes the one a release has (docs/decisions/0082): not to be looked
# into, and signed with the key in the file ANDROID_KEYSTORE names, whose password is in
# ANDROID_KEYSTORE_PASSWORD. Every package signed with that key installs over the last.
set -euo pipefail
cd "$(dirname "$0")/../.."
release=""
[ "${1:-}" != --release ] || release=1
if [ -n "$release" ]; then
  [ -f "${ANDROID_KEYSTORE:-}" ] || { echo "no key: ANDROID_KEYSTORE names no file" >&2; exit 1; }
  [ -n "${ANDROID_KEYSTORE_PASSWORD:-}" ] || { echo "no ANDROID_KEYSTORE_PASSWORD" >&2; exit 1; }
fi

[ -z "${JAVA_HOME:-}" ] || PATH="$JAVA_HOME/bin:$PATH"
javac -version >/dev/null 2>&1 || { echo "no JDK: set JAVA_HOME" >&2; exit 1; }
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/opt/homebrew/share/android-commandlinetools}}"
tools="$(ls -d "$sdk"/build-tools/* 2>/dev/null | sort -V | tail -1)"
# The newest version of Android the SDK has, or the one ANDROID_API names.
want="${ANDROID_API:-*}"
platform="$(ls -d "$sdk"/platforms/android-$want 2>/dev/null | sort -V | tail -1)"
[ -n "$tools" ] && [ -n "$platform" ] || { echo "no build-tools or no platform under $sdk" >&2; exit 1; }
[ -f target/web/index.html ] || { echo "the page is not built: web/build.sh" >&2; exit 1; }

from=tools/package/android
work=target/android
out=target/package
version="$(node -p "require('./package.json').version")"
# Android tells a newer package from an older one by a number.
code="$(node -p "const [a, b, c] = require('./package.json').version.split('.').map(Number); a * 10000 + b * 100 + c")"
api="${platform##*-}"

rm -rf "$work"
mkdir -p "$work/res/drawable" "$work/assets" "$work/classes" "$work/dex" "$out"
# The icon is made from the one drawing every package takes its own from
# (docs/decisions/0059), as Android wants one: the blocks over the tile's colour, for a
# launcher to cut to its own shape.
python3 "$from/icon.py" tools/package/icons/blitfin.svg "$work/res"
cp "$from/banner.xml" "$work/res/drawable/banner.xml"
cp -R target/web "$work/assets/web"
cp "$from/page.js" "$work/assets/page.js"

debug=--debug-mode
[ -z "$release" ] || debug=""
"$tools/aapt2" compile --dir "$work/res" -o "$work/res.zip"
"$tools/aapt2" link -o "$work/unsigned.apk" -I "$platform/android.jar" \
  --manifest "$from/AndroidManifest.xml" -A "$work/assets" $debug \
  --min-sdk-version 26 --target-sdk-version "$api" \
  --version-code "$code" --version-name "$version" "$work/res.zip"
javac --release 11 -cp "$platform/android.jar" -d "$work/classes" "$from/Main.java"
find "$work/classes" -name '*.class' -print0 |
  xargs -0 "$tools/d8" --min-api 26 --lib "$platform/android.jar" --output "$work/dex"
(cd "$work/dex" && zip -q ../unsigned.apk classes.dex)
"$tools/zipalign" -f -p 4 "$work/unsigned.apk" "$work/aligned.apk"

apk="$out/Blitfin-$version.apk"
if [ -n "$release" ]; then
  # The password from the environment, so that it is on no command line.
  "$tools/apksigner" sign --ks "$ANDROID_KEYSTORE" --ks-pass env:ANDROID_KEYSTORE_PASSWORD \
    --out "$apk" "$work/aligned.apk"
else
  key="$out/android-debug.keystore"
  [ -f "$key" ] || keytool -genkeypair -keystore "$key" -storepass android -keypass android \
    -alias debug -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Blitfin for trying"
  "$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out "$apk" "$work/aligned.apk"
fi
"$tools/apksigner" verify "$apk"
printf '%s: %s bytes, for Android %s and later (API 26), made for API %s\n' "$apk" "$(wc -c < "$apk" | tr -d ' ')" 8 "$api"

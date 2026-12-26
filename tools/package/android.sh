#!/usr/bin/env bash
# Makes Blitfin's page into an Android package (docs/decisions/0080): target/web inside an
# app that shows it in the system's WebView, for phones and televisions.
# usage: web/build.sh && tools/package/android.sh      into target/package/Blitfin-<version>.apk
# Needs: a JDK, 17 or later (JAVA_HOME, or `javac` on the path), and an Android SDK with a
# platform and build-tools (ANDROID_HOME, or where Homebrew puts the command-line tools):
#   sdkmanager "platform-tools" "build-tools;36.1.0" "platforms;android-36"
# With the SDK's own tools in the order Gradle runs them, and no Gradle.
# The package is one for trying: it can be looked into from a computer, and it is signed
# with a key made here at the first run (target/package/android-debug.keystore, with the
# password every such key has). A package from another machine does not install over it.
set -euo pipefail
cd "$(dirname "$0")/../.."

[ -z "${JAVA_HOME:-}" ] || PATH="$JAVA_HOME/bin:$PATH"
javac -version >/dev/null 2>&1 || { echo "no JDK: set JAVA_HOME" >&2; exit 1; }
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/opt/homebrew/share/android-commandlinetools}}"
tools="$(ls -d "$sdk"/build-tools/* 2>/dev/null | sort -V | tail -1)"
platform="$(ls -d "$sdk"/platforms/android-* 2>/dev/null | sort -V | tail -1)"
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
mkdir -p "$work/res/mipmap-xxxhdpi" "$work/res/drawable" "$work/assets" "$work/classes" "$work/dex" "$out"
# The icon is the one picture every package takes its own from (docs/decisions/0059).
cp tools/package/icons/blitfin.png "$work/res/mipmap-xxxhdpi/icon.png"
cp "$from/banner.xml" "$work/res/drawable/banner.xml"
cp -R target/web "$work/assets/web"
cp "$from/page.js" "$work/assets/page.js"

"$tools/aapt2" compile --dir "$work/res" -o "$work/res.zip"
"$tools/aapt2" link -o "$work/unsigned.apk" -I "$platform/android.jar" \
  --manifest "$from/AndroidManifest.xml" -A "$work/assets" --debug-mode \
  --min-sdk-version 26 --target-sdk-version "$api" \
  --version-code "$code" --version-name "$version" "$work/res.zip"
javac --release 11 -cp "$platform/android.jar" -d "$work/classes" "$from/Main.java"
find "$work/classes" -name '*.class' -print0 |
  xargs -0 "$tools/d8" --min-api 26 --lib "$platform/android.jar" --output "$work/dex"
(cd "$work/dex" && zip -q ../unsigned.apk classes.dex)
"$tools/zipalign" -f -p 4 "$work/unsigned.apk" "$work/aligned.apk"

key="$out/android-debug.keystore"
[ -f "$key" ] || keytool -genkeypair -keystore "$key" -storepass android -keypass android \
  -alias debug -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Blitfin for trying"
apk="$out/Blitfin-$version.apk"
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out "$apk" "$work/aligned.apk"
"$tools/apksigner" verify "$apk"
printf '%s: %s bytes, for Android %s and later (API 26), made for API %s\n' "$apk" "$(wc -c < "$apk" | tr -d ' ')" 8 "$api"

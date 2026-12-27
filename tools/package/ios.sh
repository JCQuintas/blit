#!/usr/bin/env bash
# Makes Blitfin's page into an iOS app (docs/decisions/0083): target/web inside an app that
# shows it in the system's WKWebView, for iPhone and iPad.
# usage: web/build.sh && tools/package/ios.sh      for Xcode's simulator
#        tools/package/ios.sh --device             for an iPhone or iPad
# Either into target/package/ios/Blitfin.app. Needs Xcode, so a Mac, and builds the
# project beside the app's one file of Swift (tools/package/ios/Blitfin.xcodeproj).
# An app for a device runs on one only when signed with an account of Apple's: IOS_TEAM
# says which team's (its ten letters and digits, of an account Xcode is signed in to).
# Without it the app is signed by nobody, which shows that it builds and runs nowhere.
set -euo pipefail
cd "$(dirname "$0")/../.."

[ -f target/web/index.html ] || { echo "the page is not built: web/build.sh" >&2; exit 1; }
xcodebuild -version >/dev/null 2>&1 || { echo "no Xcode" >&2; exit 1; }

kind=iphonesimulator
where="Xcode's simulator"
signing=()
if [ "${1:-}" = --device ]; then
  kind=iphoneos
  if [ -n "${IOS_TEAM:-}" ]; then
    where="a device, signed by team $IOS_TEAM"
    # Xcode asks Apple for what the signing takes, as it does from its own window.
    signing=(DEVELOPMENT_TEAM="$IOS_TEAM" -allowProvisioningUpdates)
  else
    where="a device, signed by nobody: it runs nowhere"
    signing=(CODE_SIGNING_ALLOWED=NO)
  fi
fi

out=target/package/ios
version="$(node -p "require('./package.json').version")"
# The number Apple tells one build of a version from the next by: the same one the
# package for Android has.
code="$(node -p "const [a, b, c] = require('./package.json').version.split('.').map(Number); a * 10000 + b * 100 + c")"

# The icon is the one picture every package takes its own from (docs/decisions/0059):
# what the project compiles is made here, around that picture.
icons="$out/Assets.xcassets/AppIcon.appiconset"
mkdir -p "$icons"
cp tools/package/icons/blitfin.png "$icons/icon.png"
echo '{"info":{"author":"xcode","version":1}}' > "$out/Assets.xcassets/Contents.json"
echo '{"images":[{"filename":"icon.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"xcode","version":1}}' > "$icons/Contents.json"

xcodebuild -quiet -project tools/package/ios/Blitfin.xcodeproj -target Blitfin \
  -configuration Release -sdk "$kind" \
  SYMROOT="$PWD/$out/build" OBJROOT="$PWD/$out/build/parts" \
  MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="$code" ${signing[@]+"${signing[@]}"} build

app="$out/Blitfin.app"
rm -rf "$app"
cp -R "$out/build/Release-$kind/Blitfin.app" "$app"
printf '%s: %s, version %s (%s), for %s\n' "$app" \
  "$(du -sh "$app" | cut -f1 | tr -d ' ')" "$version" "$code" "$where"

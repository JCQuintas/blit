#!/usr/bin/env bash
# Makes Blitfin's page into an iOS app (docs/decisions/0083): target/web inside an app that
# shows it in the system's WKWebView, for iPhone and iPad.
# usage: web/build.sh && tools/package/ios.sh      into target/package/ios/Blitfin.app
# Needs Xcode, so a Mac. With Xcode's compiler and nothing else of it, and no project: the
# app is one file of Swift and the page's files beside it.
# The app this makes runs in Xcode's simulator and on nothing else: one for a device is
# signed with an account of Apple's, which is the owner's and not done here.
set -euo pipefail
cd "$(dirname "$0")/../.."

[ -f target/web/index.html ] || { echo "the page is not built: web/build.sh" >&2; exit 1; }
sdk="$(xcrun --sdk iphonesimulator --show-sdk-path 2>/dev/null)" || { echo "no Xcode with an iOS SDK" >&2; exit 1; }

from=tools/package/ios
out=target/package/ios
app="$out/Blitfin.app"
least=16.0
version="$(node -p "require('./package.json').version")"
# The number Apple tells one build of a version from the next by: the same one the
# package for Android has.
code="$(node -p "const [a, b, c] = require('./package.json').version.split('.').map(Number); a * 10000 + b * 100 + c")"

rm -rf "$app"
mkdir -p "$app"
# For the processor of the machine it is built on, which is the simulator's too.
xcrun --sdk iphonesimulator swiftc -O -swift-version 5 -parse-as-library -module-name Blitfin \
  -sdk "$sdk" -target "$(uname -m)-apple-ios$least-simulator" -o "$app/Blitfin" "$from/Main.swift"

cp -R target/web "$app/web"
# What stands in for a browser's hold on the display is the same in both apps.
cp tools/package/android/page.js "$app/page.js"
# The icon is the one picture every package takes its own from (docs/decisions/0059).
icon() { sips -z "$1" "$1" tools/package/icons/blitfin.png --out "$app/$2" >/dev/null; }
icon 120 'AppIcon60x60@2x.png'
icon 180 'AppIcon60x60@3x.png'
icon 152 'AppIcon76x76@2x~ipad.png'
icon 167 'AppIcon83.5x83.5@2x~ipad.png'

cp "$from/Info.plist" "$app/Info.plist"
set_key() { /usr/libexec/PlistBuddy -c "$1" "$app/Info.plist"; }
set_key "Set :CFBundleShortVersionString $version"
set_key "Set :CFBundleVersion $code"
set_key "Set :MinimumOSVersion $least"
set_key "Add :CFBundleSupportedPlatforms array"
set_key "Add :CFBundleSupportedPlatforms:0 string iPhoneSimulator"
# Signed by nobody, which is all a simulator asks for.
codesign --force --sign - "$app" 2>/dev/null

printf '%s: %s, version %s (%s), for the simulator of iOS %s and later\n' "$app" \
  "$(du -sh "$app" | cut -f1 | tr -d ' ')" "$version" "$code" "$least"

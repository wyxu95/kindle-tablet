#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
identity="Kindle Tablet Local Signing"
security find-identity -p codesigning | grep -Fq "\"$identity\"" || {
    echo "Install the $identity code signing identity in your login keychain first." >&2
    exit 1
}
app="dist/Kindle Tablet.app"
mkdir -p "$app/Contents/MacOS"
sed -e 's/io.ratablet.app/org.kindletablet.desktop/g' -e 's/>ratablet</>Kindle Tablet</g' -e '/LSUIElement/{N;d;}' -e '/<\/dict>/i\
    <key>NSLocalNetworkUsageDescription</key><string>Discover your paired Kindle on this Wi-Fi network.</string>
' packaging/macos/Info.plist >"$app/Contents/Info.plist"
cp target/release/kindle-tablet "$app/Contents/MacOS/Kindle Tablet"
codesign --force --timestamp=none --sign "$identity" "$app"
codesign --verify --strict "$app"

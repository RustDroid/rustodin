#!/usr/bin/env bash
# Builds Rustodin.app and a disk image: bundle.sh <folder with the binaries> <version> <output.dmg>
#
# With SIGNING_IDENTITY set to a "Developer ID Application" certificate, the app
# is signed with it. Otherwise it gets an ad-hoc signature, which Apple Silicon
# needs to run it at all. Notarization is described in docs/development/release.md.
set -euo pipefail
binaries=$(cd "$1" && pwd)
version=$2
output=$3
cd "$(dirname "$0")/../.."

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app=$work/image/Rustodin.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m755 "$binaries/rustodin" "$binaries/rustodin-cli" "$app/Contents/MacOS/"
install -m644 assets/icons/rustodin.icns "$app/Contents/Resources/rustodin.icns"
install -m644 LICENSE-MIT LICENSE-APACHE assets/fonts/OFL.txt "$app/Contents/Resources/"
install -m644 assets/fonts/README.md "$app/Contents/Resources/FONTS.md"
# macOS accepts only numbers here.
sed "s/@SHORT_VERSION@/${version%%-*}/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

identity=${SIGNING_IDENTITY:--}
options=()
[ "$identity" = "-" ] || options=(--options runtime --timestamp)
codesign --force "${options[@]+"${options[@]}"}" --sign "$identity" "$app/Contents/MacOS/rustodin-cli"
codesign --force "${options[@]+"${options[@]}"}" --sign "$identity" "$app"
codesign --verify --strict "$app"

ln -s /Applications "$work/image/Applications"
# The system can still be reading the new files, and hdiutil then says that the
# resource is busy.
for attempt in 1 2 3 4 5; do
  hdiutil create -volname Rustodin -srcfolder "$work/image" -format UDZO -ov "$output" && exit
  sleep $((attempt * 5))
done
exit 1

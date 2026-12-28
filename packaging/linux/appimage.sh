#!/usr/bin/env bash
# Builds the AppImage from the release binaries: appimage.sh <x86_64|aarch64> <output>
set -euo pipefail
arch=$1
output=$2
cd "$(dirname "$0")/../.."

case $arch in
  x86_64)
    tool=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    runtime=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  aarch64)
    tool=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
    runtime=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
  *) echo "unknown architecture: $arch" >&2; exit 2 ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fetch() {
  curl -fsSL --retry 3 -o "$2" "$1"
  echo "$3  $2" | sha256sum --check --quiet
}
fetch "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-$arch.AppImage" "$work/tool" "$tool"
fetch "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$arch" "$work/runtime" "$runtime"
chmod +x "$work/tool"

app=$work/Rustodin.AppDir
install -Dm755 target/release/rustodin "$app/usr/bin/rustodin"
install -Dm755 target/release/rustodin-cli "$app/usr/bin/rustodin-cli"
install -Dm644 packaging/linux/60-rustodin.rules "$app/usr/share/rustodin/60-rustodin.rules"
install -Dm644 -t "$app/usr/share/doc/rustodin" LICENSE-MIT LICENSE-APACHE
install -Dm644 assets/fonts/OFL.txt "$app/usr/share/doc/rustodin/OFL.txt"
install -Dm644 assets/fonts/README.md "$app/usr/share/doc/rustodin/FONTS.md"
install -Dm644 assets/icons/rustodin-256.png "$app/usr/share/icons/hicolor/256x256/apps/rustodin.png"
install -m644 assets/icons/rustodin-256.png "$app/rustodin.png"
install -m644 packaging/linux/rustodin.desktop "$app/rustodin.desktop"
ln -s usr/bin/rustodin "$app/AppRun"

# Runners have no FUSE, so the tool unpacks itself.
ARCH=$arch APPIMAGE_EXTRACT_AND_RUN=1 "$work/tool" --runtime-file "$work/runtime" "$app" "$output"

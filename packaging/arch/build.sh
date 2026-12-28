#!/usr/bin/env bash
# Builds, installs and starts the package in a new Arch container, as root:
# build.sh <output folder>
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p "$1"
output=$(realpath "$1")

written=$(sed -n 's/^_version=//p' packaging/arch/PKGBUILD)
version=$(python3 scripts/version.py)
[ "$written" = "$version" ] || {
  echo "ERROR: PKGBUILD is for $written, and Cargo.toml for $version"
  exit 1
}

# makepkg refuses to run as root.
id builder &>/dev/null || useradd --create-home builder
chown -R builder . "$output"
git config --system --replace-all safe.directory '*'
# The tools are here already, and what the program needs comes with the package.
(cd packaging/arch && sudo -u builder env PKGDEST="$output" makepkg --noconfirm --nodeps)

# Only what the package asks for is installed, so a missing library shows here.
pacman -U --noconfirm "$output"/rustodin-*.pkg.tar.zst
namcap "$output"/rustodin-*.pkg.tar.zst || true
rustodin-cli --version
test -f /usr/lib/udev/rules.d/60-rustodin.rules

# A window that opened is still there when the time is over.
pacman -S --noconfirm --needed xorg-server-xvfb mesa
code=0
timeout 10 xvfb-run -a rustodin || code=$?
[ "$code" = 124 ] || {
  echo "ERROR: rustodin stopped on its own with code $code"
  exit 1
}

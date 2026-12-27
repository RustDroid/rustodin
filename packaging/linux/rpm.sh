#!/usr/bin/env bash
# Builds the RPM from the release binaries: rpm.sh <output folder>
set -euo pipefail
output=$1
cd "$(dirname "$0")/../.."
version=$(python3 scripts/version.py)
# RPM allows no hyphen in a version. A tilde sorts 0.1.0~alpha.1 before 0.1.0.
cargo generate-rpm -p crates/rustodin-ui --output "$output" \
  --set-metadata "version = \"${version/-/\~}\""

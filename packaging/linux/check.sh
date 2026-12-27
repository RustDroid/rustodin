#!/usr/bin/env bash
# Checks the installed DEB, the RPM and the AppImage in out/. Needs xvfb and rpm.
set -euo pipefail
rustodin-cli --version
test -f /usr/lib/udev/rules.d/60-rustodin.rules
rpm -qp --requires out/*.rpm

# A window that opened is still there when the time is over.
stays_open() {
  local code=0
  timeout 10 xvfb-run -a "$@" || code=$?
  [ "$code" = 124 ] || { echo "ERROR: $1 stopped on its own with code $code"; return 1; }
}
stays_open rustodin
APPIMAGE_EXTRACT_AND_RUN=1 stays_open ./out/*.AppImage

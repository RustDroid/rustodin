#!/usr/bin/env bash
# Runs a command and, if it fails, shows the reason on the page of the CI run.
# The complete log needs a GitHub account. That page does not.
set -o pipefail
log=$(mktemp)
"$@" 2>&1 | tee "$log" && exit
code=$?
text=$(
  sed 's/\x1b\[[0-9;]*m//g' "$log" | {
    grep -E '^error|panicked at|^test .*FAILED|ERROR:|Assertion' -A4 || true
  } | head -n 40
  echo "[...]"
  tail -n 12 "$log" | sed 's/\x1b\[[0-9;]*m//g'
)
text=${text//'%'/%25}
text=${text//$'\r'/}
text=${text//$'\n'/%0A}
echo "::error title=${1##*/} ${2:-}::$text"
exit "$code"

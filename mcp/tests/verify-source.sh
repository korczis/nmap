#!/usr/bin/env bash
set -euo pipefail

binary=${1:-nmap-metadata}
verify="$(dirname "$0")/../verify-source"
commit=$(git rev-parse HEAD)
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT

"$binary" --source-checksums > "$fixture/manifest"
"$verify" < "$fixture/manifest" | grep -Fx "All three source inputs match $commit"

# Simulate an edited checkout without touching the caller's files or index.
printf 'local edit\n' > "$fixture/README.md"
GIT_DIR=$(git rev-parse --absolute-git-dir)
export GIT_DIR GIT_WORK_TREE="$fixture"
"$verify" "$commit" < "$fixture/manifest"

reject() {
  if "$verify" "$@" > "$fixture/out" 2> "$fixture/error"; then
    echo 'Unexpectedly accepted invalid input' >&2
    exit 1
  fi
  test ! -s "$fixture/out"
  test -s "$fixture/error"
}

reject HEAD HEAD < "$fixture/manifest"
reject --help < "$fixture/manifest"
reject HEAD:README.md < "$fixture/manifest"
reject < /dev/null
head -n 2 "$fixture/manifest" | reject
sed '1y/0123456789abcdef/123456789abcdef0/' "$fixture/manifest" | reject
sed 's/README.md/other/' "$fixture/manifest" | reject
{ cat "$fixture/manifest"; printf 'extra'; } | reject
grep -Fxq "Source checksums do not match $commit" "$fixture/error"
echo 'Invalid revisions and malformed or changed inputs rejected'

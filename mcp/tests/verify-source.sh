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
  if "$@" > "$fixture/out" 2> "$fixture/error"; then
    echo 'Unexpectedly accepted invalid input' >&2
    exit 1
  fi
  test ! -s "$fixture/out"
  test -s "$fixture/error"
}

reject "$verify" HEAD HEAD < "$fixture/manifest"
reject "$verify" --help < "$fixture/manifest"
reject "$verify" HEAD:README.md < "$fixture/manifest"
reject "$verify" < /dev/null
head -n 2 "$fixture/manifest" | reject "$verify"
sed '1y/0123456789abcdef/123456789abcdef0/' "$fixture/manifest" | reject "$verify"
sed 's/README.md/other/' "$fixture/manifest" | reject "$verify"
{ cat "$fixture/manifest"; printf 'extra'; } | reject "$verify"
grep -Fxq "Source checksums do not match $commit" "$fixture/error"
echo 'Invalid revisions and malformed or changed inputs rejected'

check="$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd -P)/verify-install"
receipt="$fixture/release receipt"
installed="$fixture/installed reader"
mkdir "$receipt"
printf '%s\n' "$commit" > "$receipt/commit"
cp "$fixture/manifest" "$receipt/sources.sha256"
cp "$(command -v "$binary")" "$installed"
shasum -a 256 -b < "$installed" | cut -d' ' -f1 > "$receipt/binary.sha256"
"$check" "$installed" "$receipt" | grep -Fx "Installation matches the receipt for $commit"

# Git belongs to the verifier checkout. File arguments belong to the caller.
(
  unset GIT_DIR GIT_WORK_TREE
  cd "$fixture"
  "$check" 'installed reader' 'release receipt'
  git init -q --template= other
  cd other
  "$check" '../installed reader' '../release receipt' HEAD
  GIT_DIR="$PWD/.git" GIT_WORK_TREE="$PWD" GIT_COMMON_DIR="$PWD/.git" \
    GIT_OBJECT_DIRECTORY="$PWD/.git/objects" \
    "$check" '../installed reader' '../release receipt'
)

reject "$check"
reject "$check" "$installed" "$receipt" HEAD extra
reject "$check" "$installed" "$receipt" --help
reject "$check" "$installed" "$fixture"
reject "$check" "$fixture" "$receipt"
chmod -x "$installed"
reject "$check" "$installed" "$receipt"

# A different executable can have the same source manifest. Never run it, even on a match.
cat > "$installed" <<'SCRIPT'
#!/bin/sh
touch "$0.started"
SCRIPT
chmod +x "$installed"
reject "$check" "$installed" "$receipt"
shasum -a 256 -b < "$installed" | cut -d' ' -f1 > "$receipt/binary.sha256"
"$check" "$installed" "$receipt" "$commit"
test ! -e "$installed.started"
printf '\n' >> "$receipt/binary.sha256"
reject "$check" "$installed" "$receipt"
shasum -a 256 -b < "$installed" | cut -d' ' -f1 > "$receipt/binary.sha256"
printf 'other\n' > "$receipt/commit"
reject "$check" "$installed" "$receipt"
printf '%s\n' "$commit" > "$receipt/commit"
printf 'extra\n' >> "$receipt/sources.sha256"
reject "$check" "$installed" "$receipt"
test ! -e "$installed.started"
echo 'Installation receipt checked without running the installed file'

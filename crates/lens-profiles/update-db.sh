#!/bin/sh
set -eu

revision="${1:?usage: update-db.sh <lensfun commit>}"
if ! printf '%s' "$revision" | grep -Eq '^[0-9a-f]{40}$'; then
  echo "update-db.sh: expected a 40-character lensfun commit sha, got '$revision'" >&2
  exit 1
fi
crate="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

git -C "$work" init -q
git -C "$work" remote add origin https://github.com/lensfun/lensfun.git
git -C "$work" fetch -q --depth 1 origin "$revision"
git -C "$work" checkout -q FETCH_HEAD -- data/db docs/cc-by-sa-3.0.txt

staged="$work/staged"
mkdir -p "$staged/db"
cp "$work"/data/db/*.xml "$staged/db/"
cp "$work/docs/cc-by-sa-3.0.txt" "$staged/LICENSE-CC-BY-SA-3.0.txt"
sed "s/^Revision: \`[0-9a-f]*\`/Revision: \`$revision\`/" "$crate/data/NOTICE.md" > "$staged/NOTICE.md"

rm -f "$crate"/data/db/*.xml
cp "$staged"/db/*.xml "$crate/data/db/"
cp "$staged/LICENSE-CC-BY-SA-3.0.txt" "$crate/data/LICENSE-CC-BY-SA-3.0.txt"
cp "$staged/NOTICE.md" "$crate/data/NOTICE.md"

echo "lens database updated to $revision"

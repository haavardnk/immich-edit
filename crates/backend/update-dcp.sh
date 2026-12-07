#!/bin/sh
set -eu

revision="${1:?usage: update-dcp.sh <RawTherapee commit>}"
if ! printf '%s' "$revision" | grep -Eq '^[0-9a-f]{40}$'; then
  echo "update-dcp.sh: expected a 40-character RawTherapee commit sha, got '$revision'" >&2
  exit 1
fi
assets="$(cd "$(dirname "$0")" && pwd)/assets/dcp"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

git -C "$work" init -q
git -C "$work" remote add origin https://github.com/Beep6581/RawTherapee.git
git -C "$work" fetch -q --depth 1 --filter=blob:none origin "$revision"
git -C "$work" checkout -q FETCH_HEAD -- rtdata/dcpprofiles

staged="$work/staged"
mkdir -p "$staged/dcp"
cp "$work"/rtdata/dcpprofiles/*.dcp "$staged/dcp/"
for excluded in 'Leaf Aptus 75.dcp' 'LG Mobile LG-H815.dcp' 'MINOLTA DYNAX 7D.dcp' \
  'samsung SM-G930V.dcp' 'YI TECHNOLOGY M1.dcp'; do
  if [ ! -f "$staged/dcp/$excluded" ]; then
    echo "update-dcp.sh: excluded profile '$excluded' is no longer upstream" >&2
    exit 1
  fi
  rm "$staged/dcp/$excluded"
done
sed "s/^Revision: \`[0-9a-f]*\`/Revision: \`$revision\`/" "$assets/NOTICE.md" > "$staged/NOTICE.md"

rm -f "$assets"/*.dcp
cp "$staged"/dcp/*.dcp "$assets/"
cp "$staged/NOTICE.md" "$assets/NOTICE.md"

echo "camera profiles updated to $revision"
